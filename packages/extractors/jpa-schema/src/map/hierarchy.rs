//! Entities and their inheritance: each entity's name, its parent entity and
//! hierarchy root, the root's `@Inheritance` strategy, and the table it maps to.

use super::expand::Attr;
use super::{Mapped, Mapper};
use crate::index::At;
use crate::model::{Origin, TableKey};
use crate::syntax::{Annotation, Kind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Strategy {
    SingleTable,
    Joined,
    TablePerClass,
}

pub(super) struct Entity {
    pub ty: usize,
    pub name: String,
    pub parent: Option<usize>,
    pub root: usize,
    pub strategy: Strategy,
    /// Whether another entity extends it.
    pub extended: bool,
    /// Its table: none for an abstract root of table-per-class inheritance.
    pub table: Option<TableKey>,
}

impl<'a> Mapper<'a> {
    /// The class a type extends, when the scanned sources declare it.
    pub(super) fn superclass(&self, ty: usize) -> Option<usize> {
        let declared = &self.index.types[ty];
        let at = At {
            file: declared.file,
            scope: declared.outer.clone(),
        };
        declared.decl.supertypes.iter().find_map(|(supertype, constructed)| {
            let found = self.index.resolve(&at, &supertype.path)?;
            (*constructed || self.index.types[found].decl.kind == Kind::Class).then_some(found)
        })
    }

    /// Records a class the scanned sources don't declare that `ty` extends: what it
    /// maps, such as a mapped superclass's identifier, is missing from the mapping.
    fn missing_superclass(&mut self, ty: usize) {
        let declared = &self.index.types[ty];
        let at = At {
            file: declared.file,
            scope: declared.outer.clone(),
        };
        let missing = declared
            .decl
            .supertypes
            .iter()
            .find(|(supertype, constructed)| *constructed && self.index.resolve(&at, &supertype.path).is_none());
        if let Some((supertype, _)) = missing {
            let (path, line) = (&self.index.sources[declared.file].path, declared.decl.line);
            let (name, superclass) = (&declared.decl.name, supertype.display());
            self.unresolved(format!(
                "{path}:{line}: {name} extends {superclass}, which the scanned sources don't declare; what it maps isn't read"
            ));
        }
    }

    /// The attributes a type declares, after those of the mapped superclasses
    /// above it up to its nearest entity ancestor.
    pub(super) fn own_attributes(&self, ty: usize) -> Vec<Attr<'a>> {
        let mut chain = vec![ty];
        let mut current = self.superclass(ty);
        while let Some(ancestor) = current.filter(|ancestor| !chain.contains(ancestor)) {
            if self.by_type.contains_key(&ancestor) {
                break;
            }
            if self.type_annotation(ancestor, "MappedSuperclass").is_some() {
                chain.push(ancestor);
            }
            current = self.superclass(ancestor);
        }
        chain
            .iter()
            .rev()
            .flat_map(|ty| {
                let at = self.index.inside(*ty);
                self.index.types[*ty]
                    .decl
                    .fields
                    .iter()
                    .map(move |field| Attr { field, at: at.clone() })
            })
            .collect()
    }

    /// The entity ancestors of an entity, its root first.
    pub(super) fn ancestors(&self, entity: usize) -> Vec<usize> {
        let mut ancestors = Vec::new();
        let mut current = self.entities[entity].parent;
        while let Some(parent) = current.filter(|parent| !ancestors.contains(parent) && *parent != entity) {
            ancestors.push(parent);
            current = self.entities[parent].parent;
        }
        ancestors.reverse();
        ancestors
    }

    fn strategy(&self, ty: usize) -> Strategy {
        let inheritance = self.type_annotation(ty, "Inheritance");
        match crate::jpa::constant(inheritance.and_then(|a| crate::jpa::arg(a, "strategy"))) {
            Some("JOINED") => Strategy::Joined,
            Some("TABLE_PER_CLASS") => Strategy::TablePerClass,
            _ => Strategy::SingleTable,
        }
    }

    /// A table's namespace: its schema, qualified by its catalog.
    pub(super) fn namespace(&mut self, at: &At<'a>, annotation: Option<&'a Annotation>) -> Option<String> {
        let parts: Vec<String> = ["catalog", "schema"]
            .iter()
            .filter_map(|name| self.text(at, annotation, name))
            .collect();
        let parts: Vec<String> = parts.iter().map(|name| self.naming.physical(name)).collect();
        (!parts.is_empty()).then(|| parts.join("."))
    }

    fn own_table(&mut self, entity: usize) -> TableKey {
        let ty = self.entities[entity].ty;
        let at = self.index.inside(ty);
        let table = self.type_annotation(ty, "Table");
        let name = self.text(&at, table, "name").unwrap_or_else(|| self.entities[entity].name.clone());
        (self.namespace(&at, table), self.naming.physical(&name))
    }

    fn table_of(&mut self, entity: usize) -> Option<TableKey> {
        let Entity { root, strategy, ty, .. } = self.entities[entity];
        match strategy {
            Strategy::SingleTable if root != entity => Some(self.own_table(root)),
            Strategy::TablePerClass if self.index.types[ty].decl.modifiers.iter().any(|m| m == "abstract") => None,
            _ => Some(self.own_table(entity)),
        }
    }

    /// Each entity's parent, root, strategy and table.
    pub(super) fn relate(&mut self) {
        for entity in 0..self.entities.len() {
            let mut current = self.superclass(self.entities[entity].ty);
            let mut seen = vec![self.entities[entity].ty];
            while let Some(ancestor) = current.filter(|ancestor| !seen.contains(ancestor)) {
                if let Some(parent) = self.by_type.get(&ancestor).copied() {
                    self.entities[entity].parent = Some(parent);
                    self.entities[parent].extended = true;
                    break;
                }
                seen.push(ancestor);
                current = self.superclass(ancestor);
            }
            if current.is_none() {
                self.missing_superclass(*seen.last().expect("the entity itself"));
            }
        }
        for entity in 0..self.entities.len() {
            let root = self.ancestors(entity).first().copied().unwrap_or(entity);
            self.entities[entity].root = root;
            self.entities[entity].strategy = self.strategy(self.entities[root].ty);
        }
        for entity in 0..self.entities.len() {
            self.entities[entity].table = self.table_of(entity);
        }
    }

    /// The table an entity maps its attributes to, created, with the attributes.
    pub(super) fn tables(&mut self, entity: usize) -> Option<Mapped<'a>> {
        let table = self.entities[entity].table.clone()?;
        let Entity { root, strategy, ty, .. } = self.entities[entity];
        let mut attributes = Vec::new();
        if strategy == Strategy::TablePerClass {
            for ancestor in self.ancestors(entity) {
                attributes.extend(self.own_attributes(self.entities[ancestor].ty));
            }
        }
        attributes.extend(self.own_attributes(ty));
        let at = self.index.inside(ty);
        let span = self.span(&at, self.index.types[ty].decl.line);
        self.schema.ensure(&table, Origin::Entity, span);
        let overrides = self.overrides(&at, &self.index.types[ty].decl.annotations, false);
        let items = self.expand(attributes, &overrides, false, 0);
        Some(Mapped {
            entity,
            table,
            nullable: strategy == Strategy::SingleTable && root != entity,
            items,
        })
    }
}
