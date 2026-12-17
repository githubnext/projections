//! Foreign key constraints: their columns, and what `@ForeignKey` declares of
//! them, a name or that the database has none (`ConstraintMode.NO_CONSTRAINT`).

use super::Mapper;
use super::expand::{Attr, Item};
use crate::index::At;
use crate::jpa::{self, Family};
use crate::model::{Column, Foreign, Key, KeyKind, TableKey};
use crate::syntax::Annotation;

use super::relations::Join;

/// What a `@ForeignKey` declares of a foreign key.
#[derive(Clone, Debug, Default)]
pub(super) struct Declared {
    pub name: Option<String>,
    /// `ConstraintMode.NO_CONSTRAINT`: the join columns exist, the constraint doesn't.
    pub omitted: bool,
}

impl<'a> Mapper<'a> {
    /// What a `@ForeignKey` written at `at` declares; none declares a constraint named by the database.
    pub(super) fn declared_foreign_key(&mut self, at: &At<'a>, foreign: Option<&'a Annotation>) -> Declared {
        let omitted = jpa::constant(foreign.and_then(|f| jpa::arg(f, "value"))) == Some("NO_CONSTRAINT");
        Declared {
            name: self.text(at, foreign, "name"),
            omitted,
        }
    }

    /// The `foreignKey` of an annotation: `@JoinColumn`, `@JoinTable`, `@CollectionTable` and the like.
    pub(super) fn foreign_key_of(&mut self, at: &At<'a>, annotation: Option<&'a Annotation>, argument: &str) -> Declared {
        let foreign = jpa::nested(annotation.and_then(|a| jpa::arg(a, argument))).into_iter().next();
        self.declared_foreign_key(at, foreign)
    }

    /// The foreign key a relationship's join columns declare: the first `@JoinColumn`'s, else `@JoinColumns`'.
    pub(super) fn item_foreign_key(&mut self, item: &Item<'a>) -> Declared {
        let (annotations, at) = self.join_annotations(item);
        let first = annotations.first().copied();
        if first.is_some_and(|join| jpa::arg(join, "foreignKey").is_some()) {
            return self.foreign_key_of(&at, first, "foreignKey");
        }
        let list = self.field_annotation(&item.attr, "JoinColumns");
        self.foreign_key_of(&item.attr.at, list, "foreignKey")
    }

    /// Adds join columns to `table`, with their foreign key to `target` unless it is declared omitted.
    pub(super) fn foreign_key(
        &mut self,
        table: &TableKey,
        joins: &[Join],
        target: TableKey,
        declared: Declared,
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
        if declared.omitted {
            return;
        }
        owner.foreign.push(Foreign {
            columns: joins.iter().map(|join| join.name.clone()).collect(),
            target,
            references: joins.iter().map(|join| join.references.clone()).collect(),
            name: declared.name,
            on_delete,
            span,
        });
    }
}
