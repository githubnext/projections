//! Foreign keys: join columns and the relationships that own them.

use super::expand::{Attr, Item};
use super::ids::Shape;
use super::{Mapped, Mapper};
use crate::index::At;
use crate::jpa::{self, Family};
use crate::model::{Column, Foreign, Key, KeyKind, TableKey};
use crate::syntax::Annotation;

/// One join column: its name, the column it references and its type.
#[derive(Clone, Debug)]
pub(super) struct Join {
    pub name: String,
    pub references: String,
    pub ty: String,
    pub nullable: Option<bool>,
    pub unique: bool,
}

const RELATIONSHIPS: [&str; 4] = ["ManyToOne", "OneToOne", "OneToMany", "ManyToMany"];

impl<'a> Mapper<'a> {
    /// The entity a relationship or element collection attribute refers to: its
    /// `targetEntity`, or its type (a collection's element type, a map's value type).
    pub(super) fn target(&mut self, attr: &Attr<'a>) -> Option<usize> {
        let (position, relationship) = RELATIONSHIPS
            .iter()
            .enumerate()
            .find_map(|(position, simple)| Some((position, self.field_annotation(attr, simple)?)))
            .unzip();
        let ty = attr.field.ty.as_ref()?;
        // A to-one attribute's type is its target; a collection's is its element (a map's, its value).
        let single = position.is_some_and(|position| position < 2);
        let element = if single { ty } else { ty.args.last().unwrap_or(ty) };
        let path = jpa::class(relationship.and_then(|r| jpa::arg(r, "targetEntity")))
            .map(<[String]>::to_vec)
            .unwrap_or_else(|| element.path.clone());
        let found = self.index.resolve(&attr.at, &path).and_then(|ty| self.by_type.get(&ty).copied());
        if found.is_none() {
            let source = &self.index.sources[attr.at.file].path;
            let line = attr.field.line;
            let name = path.join(".");
            self.unresolved(format!(
                "{source}:{line}: {}'s target {name} isn't an entity in the scanned sources",
                attr.field.name
            ));
        }
        found
    }

    /// The `@JoinColumn`s an attribute declares, or an `@AssociationOverride` gives it.
    fn join_annotations(&self, item: &Item<'a>) -> (Vec<&'a Annotation>, At<'a>) {
        if let Some(joins) = &item.joins {
            return joins.clone();
        }
        let attr = &item.attr;
        let mut joins: Vec<&'a Annotation> = self.field_annotation(attr, "JoinColumn").into_iter().collect();
        if let Some(list) = self.field_annotation(attr, "JoinColumns") {
            joins.extend(jpa::nested(jpa::arg(list, "value")));
        }
        (joins, attr.at.clone())
    }

    /// Join columns referencing `target`'s key: as `annotations` declare them, or
    /// JPA's default `<prefix>_<referenced column>` for each key column.
    pub(super) fn joins(&mut self, annotations: &[&'a Annotation], at: &At<'a>, target: usize, prefix: &str) -> Vec<Join> {
        let key = self.key_columns(target);
        if annotations.is_empty() {
            return key
                .iter()
                .map(|column| Join {
                    name: self.naming.physical(&format!("{prefix}_{}", column.logical)),
                    references: column.name.clone(),
                    ty: column.ty.clone(),
                    nullable: None,
                    unique: false,
                })
                .collect();
        }
        let table = self.entities[target].table.clone();
        let mut joins = Vec::new();
        for (position, annotation) in annotations.iter().enumerate() {
            let referenced = self
                .text(at, Some(annotation), "referencedColumnName")
                .map(|name| self.naming.physical(&name));
            let column = match &referenced {
                Some(name) => key.iter().find(|column| &column.name == name),
                None => key.get(position),
            };
            let references = referenced.clone().or_else(|| column.map(|c| c.name.clone())).unwrap_or_default();
            let logical = column.map_or(references.clone(), |c| c.logical.clone());
            let name = self
                .text(at, Some(annotation), "name")
                .unwrap_or_else(|| format!("{prefix}_{logical}"));
            let ty = column
                .map(|c| c.ty.clone())
                .or_else(|| self.column_type(table.as_ref(), &references));
            joins.push(Join {
                name: self.naming.physical(&name),
                references,
                ty: ty.unwrap_or_else(|| "unknown".to_owned()),
                nullable: jpa::boolean(jpa::arg(annotation, "nullable")),
                unique: jpa::boolean(jpa::arg(annotation, "unique")) == Some(true),
            });
        }
        joins
    }

    fn column_type(&self, table: Option<&TableKey>, name: &str) -> Option<String> {
        Some(self.schema.table(table?)?.column(name)?.ty.clone())
    }

    /// The join columns of a relationship attribute referencing `target`.
    pub(super) fn item_joins(&mut self, item: &Item<'a>, target: usize) -> Vec<Join> {
        let (annotations, at) = self.join_annotations(item);
        let prefix = item.attr.field.name.clone();
        self.joins(&annotations, &at, target, &prefix)
    }

    /// The foreign key name a join column's `@ForeignKey` gives.
    pub(super) fn foreign_key_name(&mut self, annotations: &[&'a Annotation], at: &At<'a>) -> Option<String> {
        let foreign = jpa::nested(jpa::arg(annotations.first()?, "foreignKey")).into_iter().next();
        self.text(at, foreign, "name")
    }

    /// Adds join columns to `table`, with their foreign key to `target`.
    pub(super) fn foreign_key(
        &mut self,
        table: &TableKey,
        joins: &[Join],
        target: TableKey,
        name: Option<String>,
        attr: &Attr<'a>,
        nullable: impl Fn(&Join) -> bool,
    ) {
        let span = self.span(&attr.at, attr.field.line);
        let on_delete = self
            .annotation(&attr.at, &attr.field.annotations, Family::Hibernate, "OnDelete", false)
            .and_then(|annotation| jpa::constant(jpa::arg(annotation, "action")))
            .map(str::to_owned);
        let Some(owner) = self.schema.table_mut(table) else { return };
        for join in joins {
            let mut column = Column::new(join.name.clone(), join.ty.clone(), span);
            column.nullable = nullable(join);
            owner.add(column);
            if join.unique {
                owner.add_key(Key {
                    kind: KeyKind::Unique,
                    name: None,
                    columns: vec![join.name.clone()],
                    orders: None,
                    index: false,
                    span,
                });
            }
        }
        owner.foreign.push(Foreign {
            columns: joins.iter().map(|join| join.name.clone()).collect(),
            target,
            references: joins.iter().map(|join| join.references.clone()).collect(),
            name,
            on_delete,
            span,
        });
    }

    /// A `@ManyToOne` or owning `@OneToOne`: join columns in the entity's table.
    fn owning(&mut self, mapped: &Mapped<'a>, item: &Item<'a>, one: bool) {
        let attr = &item.attr;
        let Some(target) = self.target(attr) else { return };
        let Some(target_table) = self.entities[target].table.clone() else {
            return;
        };
        let joins = self.item_joins(item, target);
        let (annotations, at) = self.join_annotations(item);
        let name = self.foreign_key_name(&annotations, &at);
        let relationship = self.field_annotation(attr, if one { "OneToOne" } else { "ManyToOne" });
        let required = item.id || jpa::boolean(relationship.and_then(|r| jpa::arg(r, "optional"))) == Some(false);
        let forced = mapped.nullable && !item.id;
        self.foreign_key(&mapped.table, &joins, target_table, name, attr, |join| {
            forced || !(required || join.nullable == Some(false))
        });
        if one && !item.id && !joins.is_empty() {
            let span = self.span(&attr.at, attr.field.line);
            let columns = joins.iter().map(|join| join.name.clone()).collect();
            if let Some(table) = self.schema.table_mut(&mapped.table) {
                table.add_key(Key {
                    kind: KeyKind::Unique,
                    name: None,
                    columns,
                    orders: None,
                    index: false,
                    span,
                });
            }
        }
    }

    /// The second pass: each relationship's foreign keys and join tables.
    pub(super) fn relations(&mut self, mapped: &Mapped<'a>) {
        for item in &mapped.items {
            match self.shape(&item.attr) {
                Shape::ToOne { one } => self.owning(mapped, item, one),
                Shape::OneToMany => self.one_to_many(mapped, item),
                Shape::ManyToMany => self.many_to_many(mapped, item),
                Shape::Collection => self.element_collection(mapped, item),
                Shape::Basic | Shape::Inverse => {}
            }
        }
    }
}
