//! Keys: primary keys, a joined subclass's key and foreign key to its parent,
//! the discriminator column, and the indexes and unique constraints `@Table`,
//! `@JoinTable` and `@CollectionTable` declare.

use super::hierarchy::{Entity, Strategy};
use super::{Mapped, Mapper};
use crate::index::At;
use crate::jpa;
use crate::model::{Column, Foreign, Key, KeyKind, Span, TableKey};
use crate::syntax::Annotation;

impl<'a> Mapper<'a> {
    /// The table's primary key; a joined subclass's table also gets its key columns
    /// and their foreign key to its parent's table.
    pub(super) fn primary_key(&mut self, mapped: &Mapped<'a>) {
        let Entity { parent, strategy, ty, .. } = self.entities[mapped.entity];
        let key = self.key_columns(mapped.entity);
        let at = self.index.inside(ty);
        let span = self.span(&at, self.index.types[ty].decl.line);
        let parent = parent.filter(|_| strategy == Strategy::Joined);
        let parent_table = parent.and_then(|parent| self.entities[parent].table.clone());
        let references: Vec<String> = parent
            .map(|parent| self.key_columns(parent))
            .unwrap_or_default()
            .into_iter()
            .map(|c| c.name)
            .collect();
        // A `@PrimaryKeyJoinColumn`'s `@ForeignKey`, else its `@PrimaryKeyJoinColumns` container's.
        let join = self
            .type_annotation(ty, "PrimaryKeyJoinColumn")
            .filter(|join| jpa::arg(join, "foreignKey").is_some())
            .or_else(|| self.type_annotation(ty, "PrimaryKeyJoinColumns"));
        let declared = self.foreign_key_of(&at, join, "foreignKey");
        let Some(table) = self.schema.table_mut(&mapped.table) else {
            return;
        };
        if let Some(target) = parent_table {
            for column in &key {
                let mut added = Column::new(column.name.clone(), column.ty.clone(), span);
                added.nullable = false;
                table.add(added);
            }
            if !declared.omitted {
                table.foreign.push(Foreign {
                    columns: key.iter().map(|column| column.name.clone()).collect(),
                    target,
                    references,
                    name: declared.name,
                    on_delete: None,
                    span,
                });
            }
        }
        if !key.is_empty() {
            let columns = key.into_iter().map(|column| column.name).collect();
            table.add_key(Key {
                kind: KeyKind::Primary,
                name: None,
                columns,
                orders: None,
                index: false,
                span,
            });
        }
    }

    /// The discriminator column of a single-table hierarchy with subclasses, or one `@DiscriminatorColumn` declares.
    pub(super) fn discriminator(&mut self, mapped: &Mapped<'a>) {
        let Entity {
            root,
            strategy,
            extended,
            ty,
            ..
        } = self.entities[mapped.entity];
        let annotation = self.type_annotation(ty, "DiscriminatorColumn");
        let needed = root == mapped.entity && (annotation.is_some() || (strategy == Strategy::SingleTable && extended));
        if !needed || strategy == Strategy::TablePerClass {
            return;
        }
        let at = self.index.inside(ty);
        let name = self.text(&at, annotation, "name").unwrap_or_else(|| "DTYPE".to_owned());
        let kind = jpa::constant(annotation.and_then(|a| jpa::arg(a, "discriminatorType")));
        let ty_name = match kind {
            Some("INTEGER") => "Integer",
            Some("CHAR") => "Character",
            _ => "String",
        };
        let mut column = Column::new(
            self.naming.physical(&name),
            ty_name.to_owned(),
            self.span(&at, self.index.types[ty].decl.line),
        );
        column.nullable = false;
        column.discriminator = true;
        if ty_name == "String" {
            column.length = Some(self.integer(&at, annotation, "length").unwrap_or(31));
        }
        if let Some(table) = self.schema.table_mut(&mapped.table) {
            table.add(column);
        }
    }

    /// An `@Index`'s columns and their orders: `columnList = "last_name, first_name DESC"`.
    fn column_list(&self, list: &str) -> (Vec<String>, Option<Vec<String>>) {
        let mut columns = Vec::new();
        let mut orders = Vec::new();
        for part in list.split(',').map(str::trim).filter(|part| !part.is_empty()) {
            let mut words = part.split_whitespace();
            columns.push(self.naming.physical(words.next().unwrap_or_default()));
            orders.push(words.next().map_or("asc".to_owned(), str::to_lowercase));
        }
        let ordered = orders.iter().any(|order| order != "asc");
        (columns, ordered.then_some(orders))
    }

    /// The `indexes` and `uniqueConstraints` an annotation (`@Table`, `@JoinTable`, `@CollectionTable`) declares.
    pub(super) fn declared_keys(&mut self, table: &TableKey, at: &At<'a>, annotation: Option<&'a Annotation>, span: Span) {
        let Some(annotation) = annotation else { return };
        let mut keys = Vec::new();
        for index in jpa::nested(jpa::arg(annotation, "indexes")) {
            let list = self.text(at, Some(index), "columnList").unwrap_or_default();
            let (columns, orders) = self.column_list(&list);
            let unique = self.flag(at, Some(index), "unique") == Some(true);
            let kind = if unique { KeyKind::Unique } else { KeyKind::Index };
            let name = self.text(at, Some(index), "name");
            keys.push(Key {
                kind,
                name,
                columns,
                orders,
                index: true,
                span,
            });
        }
        for constraint in jpa::nested(jpa::arg(annotation, "uniqueConstraints")) {
            let names: Vec<String> = jpa::items(jpa::arg(constraint, "columnNames"))
                .into_iter()
                .filter_map(|expr| self.index.text(at, expr))
                .map(|name| self.naming.physical(&name))
                .collect();
            let name = self.text(at, Some(constraint), "name");
            keys.push(Key {
                kind: KeyKind::Unique,
                name,
                columns: names,
                orders: None,
                index: false,
                span,
            });
        }
        if let Some(table) = self.schema.table_mut(table) {
            for key in keys.into_iter().filter(|key| !key.columns.is_empty()) {
                table.add_key(key);
            }
        }
    }
}
