//! Primary keys: the columns of each entity's identifier, as the tables and
//! join tables that reference the entity see them.

use super::hierarchy::{Entity, Strategy};
use super::{KeyColumn, Mapper};
use crate::jpa;

/// What an attribute maps to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shape {
    Basic,
    /// `@ManyToOne`, or `@OneToOne` owning its foreign key (`one`).
    ToOne {
        one: bool,
    },
    /// A `@OneToMany` that owns the relationship: no `mappedBy`.
    OneToMany,
    /// A `@ManyToMany` that owns its join table.
    ManyToMany,
    /// An `@ElementCollection`.
    Collection,
    /// The inverse side of a relationship (`mappedBy`), which maps nothing.
    Inverse,
}

impl<'a> Mapper<'a> {
    pub(super) fn shape(&self, attr: &super::expand::Attr<'a>) -> Shape {
        let mapped_by = |simple: &str| {
            self.field_annotation(attr, simple)
                .map(|annotation| jpa::arg(annotation, "mappedBy").is_some())
        };
        if self.field_annotation(attr, "ManyToOne").is_some() {
            return Shape::ToOne { one: false };
        }
        match (mapped_by("OneToOne"), mapped_by("OneToMany"), mapped_by("ManyToMany")) {
            (Some(true), _, _) | (_, Some(true), _) | (_, _, Some(true)) => Shape::Inverse,
            (Some(false), _, _) => Shape::ToOne { one: true },
            (_, Some(false), _) => Shape::OneToMany,
            (_, _, Some(false)) => Shape::ManyToMany,
            _ if self.field_annotation(attr, "ElementCollection").is_some() => Shape::Collection,
            _ => Shape::Basic,
        }
    }

    /// The logical name of a basic attribute's column: its `@Column` name, or the attribute's.
    pub(super) fn logical(&mut self, item: &super::expand::Item<'a>) -> String {
        let (column, at) = match &item.column {
            Some((annotation, at)) => (Some(*annotation), at.clone()),
            None => (self.field_annotation(&item.attr, "Column"), item.attr.at.clone()),
        };
        self.text(&at, column, "name").unwrap_or_else(|| item.attr.field.name.clone())
    }

    /// The root entity's identifier columns: basic `@Id` attributes, an `@EmbeddedId`'s
    /// attributes, and the foreign key of an `@Id` relationship (a derived identity).
    fn root_key(&mut self, entity: usize) -> Vec<KeyColumn> {
        let ty = self.entities[entity].ty;
        let at = self.index.inside(ty);
        let overrides = self.overrides(&at, &self.index.types[ty].decl.annotations, false);
        let attributes = self.own_attributes(ty);
        let items = self.expand(attributes, &overrides, false, 0);
        let mut key = Vec::new();
        for item in items.iter().filter(|item| item.id) {
            match self.shape(&item.attr) {
                Shape::Basic => {
                    let logical = self.logical(item);
                    let ty = item.attr.field.ty.as_ref().map(|ty| ty.display()).unwrap_or_default();
                    key.push(KeyColumn {
                        name: self.naming.physical(&logical),
                        logical,
                        ty,
                    });
                }
                Shape::ToOne { .. } => {
                    let Some(target) = self.target(&item.attr) else { continue };
                    for join in self.item_joins(item, target) {
                        key.push(KeyColumn {
                            logical: join.name.clone(),
                            name: join.name,
                            ty: join.ty,
                        });
                    }
                }
                _ => {}
            }
        }
        key
    }

    /// A joined subclass's key: its parent's, renamed by `@PrimaryKeyJoinColumn`s.
    fn joined_key(&mut self, entity: usize, parent: usize) -> Vec<KeyColumn> {
        let ty = self.entities[entity].ty;
        let at = self.index.inside(ty);
        let mut joins: Vec<_> = self.type_annotation(ty, "PrimaryKeyJoinColumn").into_iter().collect();
        if let Some(list) = self.type_annotation(ty, "PrimaryKeyJoinColumns") {
            joins.extend(jpa::nested(jpa::arg(list, "value")));
        }
        let mut key = self.key_columns(parent);
        for (column, join) in key.iter_mut().zip(joins) {
            if let Some(name) = self.text(&at, Some(join), "name") {
                column.name = self.naming.physical(&name);
                column.logical = name;
            }
        }
        key
    }

    /// The columns of an entity's primary key.
    pub(super) fn key_columns(&mut self, entity: usize) -> Vec<KeyColumn> {
        if let Some(key) = self.keys.get(&entity) {
            return key.clone();
        }
        // An identity derived from a relationship that leads back here has no key yet.
        if !self.resolving.insert(entity) {
            return Vec::new();
        }
        let Entity {
            root, strategy, parent, ..
        } = self.entities[entity];
        let key = match parent {
            Some(parent) if strategy == Strategy::Joined => self.joined_key(entity, parent),
            Some(_) => self.key_columns(root),
            None => self.root_key(entity),
        };
        self.resolving.remove(&entity);
        self.keys.insert(entity, key.clone());
        key
    }
}
