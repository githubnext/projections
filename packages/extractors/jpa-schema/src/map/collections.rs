//! Collection-valued attributes: join tables for `@ManyToMany` and
//! unidirectional `@OneToMany`, a `@OneToMany`'s join column in the target's
//! table, and `@ElementCollection` collection tables.

use super::expand::{Attr, Item};
use super::ids::Shape;
use super::relations::Join;
use super::{Mapped, Mapper};
use crate::jpa;
use crate::model::{Key, KeyKind, Origin, TableKey};

/// Java's and Kotlin's set types, whose join and collection tables Hibernate keys by every column.
const SETS: [&str; 7] = [
    "Set",
    "HashSet",
    "LinkedHashSet",
    "SortedSet",
    "TreeSet",
    "NavigableSet",
    "MutableSet",
];

fn is_set(attr: &Attr<'_>) -> bool {
    attr.field.ty.as_ref().is_some_and(|ty| SETS.contains(&ty.simple()))
}

fn names(joins: &[Join]) -> Vec<String> {
    joins.iter().map(|join| join.name.clone()).collect()
}

impl<'a> Mapper<'a> {
    fn key(&mut self, table: &TableKey, kind: KeyKind, columns: Vec<String>, attr: &Attr<'a>) {
        let span = self.span(&attr.at, attr.field.line);
        if let Some(table) = self.schema.table_mut(table) {
            table.add_key(Key {
                kind,
                name: None,
                columns,
                orders: None,
                index: false,
                span,
            });
        }
    }

    /// The name of `target`'s attribute that is the inverse side of `name`'s relationship.
    fn inverse(&self, target: usize, name: &str) -> Option<String> {
        let attributes = self.own_attributes(self.entities[target].ty);
        attributes.into_iter().find_map(|attr| {
            let relationship = ["ManyToMany", "OneToMany"]
                .iter()
                .find_map(|simple| self.field_annotation(&attr, simple))?;
            let mapped_by = jpa::arg(relationship, "mappedBy").and_then(|expr| self.index.text(&attr.at, expr))?;
            (mapped_by == name).then(|| attr.field.name.clone())
        })
    }

    /// A `@OneToMany` without `mappedBy`: a join column in the target's table when
    /// it declares one, and otherwise a join table.
    pub(super) fn one_to_many(&mut self, mapped: &Mapped<'a>, item: &Item<'a>) {
        let attr = &item.attr;
        let Some(target) = self.target(attr) else { return };
        let declared = self.field_annotation(attr, "JoinColumn").is_some() || self.field_annotation(attr, "JoinColumns").is_some();
        if !declared && item.joins.is_none() {
            return self.join_table(mapped, item, target, true);
        }
        let Some(target_table) = self.entities[target].table.clone() else {
            return;
        };
        let joins = self.item_joins(item, mapped.entity);
        let declared = self.item_foreign_key(item);
        self.foreign_key(&target_table, &joins, mapped.table.clone(), declared, attr, |join| {
            join.nullable != Some(false)
        });
    }

    pub(super) fn many_to_many(&mut self, mapped: &Mapped<'a>, item: &Item<'a>) {
        if let Some(target) = self.target(&item.attr) {
            self.join_table(mapped, item, target, false);
        }
    }

    /// A join table with foreign keys to the owner's table and the target's.
    fn join_table(&mut self, mapped: &Mapped<'a>, item: &Item<'a>, target: usize, one_to_many: bool) {
        let attr = &item.attr;
        let Some(target_table) = self.entities[target].table.clone() else {
            return;
        };
        let annotation = self.field_annotation(attr, "JoinTable");
        let default = self.naming.join_table(&mapped.table.1, &attr.field.name, &target_table.1);
        let name = self.text(&attr.at, annotation, "name").map(|name| self.naming.physical(&name));
        let key = (self.namespace(&attr.at, annotation), name.unwrap_or(default));
        let span = self.span(&attr.at, attr.field.line);
        self.schema.ensure(&key, Origin::JoinTable, span);
        let owner = self.entities[mapped.entity].name.clone();
        let prefix = self.inverse(target, &attr.field.name).unwrap_or(owner);
        let owner_joins = jpa::nested(annotation.and_then(|a| jpa::arg(a, "joinColumns")));
        let owner_joins = self.joins(&owner_joins, &attr.at, mapped.entity, &prefix);
        let inverse_joins = jpa::nested(annotation.and_then(|a| jpa::arg(a, "inverseJoinColumns")));
        let inverse_joins = self.joins(&inverse_joins, &attr.at, target, &attr.field.name);
        let owner_key = self.foreign_key_of(&attr.at, annotation, "foreignKey");
        let inverse_key = self.foreign_key_of(&attr.at, annotation, "inverseForeignKey");
        self.foreign_key(&key, &owner_joins, mapped.table.clone(), owner_key, attr, |_| false);
        self.foreign_key(&key, &inverse_joins, target_table, inverse_key, attr, |_| false);
        if is_set(attr) {
            let columns = [names(&owner_joins), names(&inverse_joins)].concat();
            self.key(&key, KeyKind::Primary, columns, attr);
        }
        if one_to_many {
            self.key(&key, KeyKind::Unique, names(&inverse_joins), attr);
        }
        self.declared_keys(&key, &attr.at, annotation, span);
    }

    /// An `@ElementCollection`'s collection table: a foreign key to the owner, and
    /// the element's column, or an embeddable element's columns.
    pub(super) fn element_collection(&mut self, mapped: &Mapped<'a>, item: &Item<'a>) {
        let attr = &item.attr;
        let annotation = self.field_annotation(attr, "CollectionTable");
        let owner = self.entities[mapped.entity].name.clone();
        let name = self
            .text(&attr.at, annotation, "name")
            .unwrap_or_else(|| format!("{owner}_{}", attr.field.name));
        let key = (self.namespace(&attr.at, annotation), self.naming.physical(&name));
        let span = self.span(&attr.at, attr.field.line);
        self.schema.ensure(&key, Origin::CollectionTable, span);
        let joins = jpa::nested(annotation.and_then(|a| jpa::arg(a, "joinColumns")));
        let joins = self.joins(&joins, &attr.at, mapped.entity, &owner);
        let declared = self.foreign_key_of(&attr.at, annotation, "foreignKey");
        self.foreign_key(&key, &joins, mapped.table.clone(), declared, attr, |_| false);
        self.element_columns(&key, item, &joins);
        self.declared_keys(&key, &attr.at, annotation, span);
    }

    /// An element collection's element columns in its table `key`: the element's,
    /// keyed with the join columns for a set, or an embeddable element's, whose
    /// relationships map join columns there too.
    fn element_columns(&mut self, key: &TableKey, item: &Item<'a>, joins: &[Join]) {
        let attr = &item.attr;
        let Some(ty) = attr.field.ty.as_ref() else { return };
        let element = ty.args.last().unwrap_or(ty).clone();
        let embeddable = self
            .index
            .resolve(&attr.at, &element.path)
            .filter(|ty| self.type_annotation(*ty, "Embeddable").is_some());
        if let Some(embeddable) = embeddable {
            let overrides = self.overrides(&attr.at, &attr.field.annotations, attr.field.parameter);
            let attributes = self.own_attributes(embeddable);
            for inner in self.expand(attributes, &overrides, false, 1) {
                self.element_attribute(key, &inner);
            }
            return;
        }
        let column = self.add_basic(key, item, &element, false);
        if is_set(attr) {
            if let Some(table) = self.schema.table_mut(key) {
                table
                    .columns
                    .iter_mut()
                    .filter(|c| c.name == column)
                    .for_each(|c| c.nullable = false);
            }
            self.key(key, KeyKind::Primary, [names(joins), vec![column]].concat(), attr);
        }
    }

    /// One attribute of an embeddable collection element, in the collection table `key`.
    fn element_attribute(&mut self, key: &TableKey, inner: &Item<'a>) {
        match self.shape(&inner.attr) {
            Shape::Basic if !self.refers_to_entity(inner) => {
                let ty = inner.attr.field.ty.clone().expect("persistent fields have types");
                self.add_basic(key, inner, &ty, false);
            }
            Shape::ToOne { one } => self.owning(key, false, inner, one),
            Shape::Basic | Shape::Inverse => {}
            Shape::OneToMany | Shape::ManyToMany | Shape::Collection => {
                let (path, line) = (&self.index.sources[inner.attr.at.file].path, inner.attr.field.line);
                let name = &inner.attr.field.name;
                self.unresolved(format!(
                    "{path}:{line}: {name} is a collection inside an element collection's embeddable, which isn't mapped"
                ));
            }
        }
    }
}
