//! Maps the scanned sources' JPA annotations to the physical schema they
//! describe, following the JPA specification's defaults as Hibernate applies
//! them. Entities are mapped in two passes: first every table with its own
//! columns and keys, then the relationships, whose foreign keys need the tables
//! they reference.

mod collections;
mod columns;
mod expand;
mod foreign;
mod hierarchy;
mod ids;
mod keys;
mod relations;
mod values;

use crate::index::{At, Index};
use crate::jpa::{self, Family};
use crate::model::{Schema, Span, TableKey};
use crate::naming::Naming;
use crate::syntax::Annotation;
use expand::Item;
use hierarchy::Entity;
use std::collections::{BTreeMap, BTreeSet};

/// A primary key column as other tables reference it.
#[derive(Clone, Debug)]
pub(crate) struct KeyColumn {
    /// The name JPA's defaults build on, before physical naming.
    logical: String,
    name: String,
    ty: String,
}

/// The attributes one entity maps to one table.
struct Mapped<'a> {
    entity: usize,
    table: TableKey,
    /// Single-table inheritance: a subclass's columns accept null, since other rows have none.
    nullable: bool,
    items: Vec<Item<'a>>,
}

pub(crate) struct Mapper<'a> {
    index: &'a Index<'a>,
    naming: Naming,
    schema: Schema,
    entities: Vec<Entity>,
    /// Entities by the index of the type that declares them.
    by_type: BTreeMap<usize, usize>,
    keys: BTreeMap<usize, Vec<KeyColumn>>,
    resolving: BTreeSet<usize>,
}

impl<'a> Mapper<'a> {
    fn span(&self, at: &At<'a>, line: usize) -> Span {
        Span { file: at.file, line }
    }

    /// A JPA annotation of a type declaration.
    fn type_annotation(&self, ty: usize, simple: &str) -> Option<&'a Annotation> {
        let declared = &self.index.types[ty];
        jpa::find(
            self.index.unit(declared.file),
            &declared.decl.annotations,
            Family::Persistence,
            simple,
            false,
        )
    }

    /// An annotation of `family` among `annotations`, written at `at`.
    fn annotation(
        &self,
        at: &At<'a>,
        annotations: &'a [Annotation],
        family: Family,
        simple: &str,
        parameter: bool,
    ) -> Option<&'a Annotation> {
        jpa::find(self.index.unit(at.file), annotations, family, simple, parameter)
    }

    /// Every entity, then how they relate.
    fn discover(&mut self) {
        for ty in 0..self.index.types.len() {
            let Some(annotation) = self.type_annotation(ty, "Entity") else {
                continue;
            };
            let at = self.index.inside(ty);
            let name = self.text(&at, Some(annotation), "name");
            let entity = self.entities.len();
            self.entities.push(Entity {
                ty,
                name: name.unwrap_or_else(|| self.index.types[ty].decl.name.clone()),
                parent: None,
                root: entity,
                strategy: hierarchy::Strategy::SingleTable,
                extended: false,
                table: None,
            });
            self.by_type.insert(ty, entity);
        }
        self.relate();
    }

    fn unresolved(&mut self, message: String) {
        if !self.schema.unresolved.contains(&message) {
            self.schema.unresolved.push(message);
        }
    }

    pub(crate) fn map(index: &'a Index<'a>, naming: Naming) -> Schema {
        let mut mapper = Mapper {
            index,
            naming,
            schema: Schema::default(),
            entities: Vec::new(),
            by_type: BTreeMap::new(),
            keys: BTreeMap::new(),
            resolving: BTreeSet::new(),
        };
        mapper.discover();
        let mapped: Vec<Mapped<'a>> = (0..mapper.entities.len()).flat_map(|entity| mapper.tables(entity)).collect();
        for item in &mapped {
            mapper.columns(item);
        }
        for item in &mapped {
            mapper.relations(item);
        }
        mapper.schema
    }
}
