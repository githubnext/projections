//! `CREATE INDEX`, and the drops and renames of indexes and constraints.

use super::Applier;
use crate::schema::Constraint;
use crate::values::object;
use serde_json::json;
use sqlparser::ast::{AlterIndexOperation, CreateIndex, IndexType, ObjectName};
use sqlparser::keywords::Keyword;

impl<'x, 's, 'a> Applier<'x, 's, 'a> {
    pub(super) fn create_index(&mut self, index: &CreateIndex) -> bool {
        let table = object(&index.table_name);
        if self.excluded(&table) {
            return true;
        }
        let tokens = self.tokens();
        let name = index.name.as_ref().map(object);
        let on = tokens.find_keyword(0, tokens.len(), Keyword::ON).unwrap_or(0);
        let open = tokens.open(on, tokens.len());
        let (columns, mut data) = self.index_columns(&index.columns, open);
        match &index.using {
            None | Some(IndexType::BTree) => {}
            Some(using) => {
                data.insert("using".into(), json!(using.to_string().to_ascii_lowercase()));
            }
        }
        if index.predicate.is_some() {
            let after = open.and_then(|open| tokens.closing(open)).unwrap_or(0);
            if let Some(at) = tokens.find_keyword(after, tokens.len(), Keyword::WHERE) {
                data.insert("where".into(), json!(tokens.text(at + 1, tokens.len() - 1)));
            }
        }
        if !index.include.is_empty() {
            let include: Vec<&str> = index.include.iter().map(|ident| ident.value.as_str()).collect();
            data.insert("include".into(), json!(include));
        }
        if index.nulls_distinct == Some(false) {
            data.insert("nullsNotDistinct".into(), json!(true));
        }
        let line = tokens.line();
        let origin = self.origin(line);
        let exists = name.as_ref().is_some_and(|name| self.index(name).is_some());
        if exists && index.if_not_exists {
            return true;
        }
        if exists {
            let name = name.clone().unwrap_or_default();
            self.note(
                line,
                format!("creates index {name}, which already exists; the new definition replaces it"),
            );
            self.drop_constraint(&table, &name, true, line);
        }
        let Some(target) = self.schema.table_mut(&table) else {
            return false;
        };
        target.constraints.push(Constraint {
            kind: if index.unique { "unique" } else { "index" },
            name,
            columns,
            origin,
            data,
        });
        true
    }

    /// The table and position of the index or constraint named `name`.
    pub(super) fn index(&self, name: &str) -> Option<(usize, usize)> {
        self.schema.tables.iter().enumerate().find_map(|(table, t)| {
            let at = t.constraints.iter().position(|c| c.name.as_deref() == Some(name))?;
            Some((table, at))
        })
    }

    /// Drops the constraint, index or foreign key of `table` named `name`. PostgreSQL names a primary key declared
    /// without a name `<table>_pkey`.
    pub(super) fn drop_constraint(&mut self, table: &str, name: &str, if_exists: bool, line: usize) -> bool {
        let before = self.schema.foreign_keys.len();
        self.schema
            .foreign_keys
            .retain(|key| !(key.from == table && key.name.as_deref() == Some(name)));
        let mut dropped = self.schema.foreign_keys.len() != before;
        if let Some(target) = self.schema.table_mut(table) {
            let before = target.constraints.len();
            let unnamed_key = format!("{table}_pkey");
            target.constraints.retain(|c| {
                let named = c.name.as_deref() == Some(name);
                let primary = c.kind == "primary-key" && c.name.is_none() && name == unnamed_key;
                !named && !primary
            });
            if !target.constraints.iter().any(|c| c.kind == "primary-key") {
                for column in &mut target.columns {
                    column.primary_key = false;
                }
            }
            dropped |= target.constraints.len() != before;
        }
        if !dropped && !if_exists {
            self.note(line, format!("drops constraint {name} of {table}, which doesn't exist"));
        }
        true
    }

    pub(super) fn drop_primary_key(&mut self, table: &str) -> bool {
        let Some(target) = self.schema.table_mut(table) else { return false };
        target.constraints.retain(|c| c.kind != "primary-key");
        for column in &mut target.columns {
            column.primary_key = false;
        }
        true
    }

    /// Renames a constraint or index, and a foreign key of that name.
    pub(super) fn rename_constraint(&mut self, from: &str, to: &str) -> bool {
        let mut renamed = false;
        for key in self.schema.foreign_keys.iter_mut().filter(|key| key.name.as_deref() == Some(from)) {
            key.name = Some(to.to_owned());
            renamed = true;
        }
        if let Some((table, at)) = self.index(from) {
            self.schema.tables[table].constraints[at].name = Some(to.to_owned());
            renamed = true;
        }
        renamed
    }

    /// `ALTER INDEX ... RENAME TO`.
    pub(super) fn alter_index(&mut self, name: &ObjectName, operation: &AlterIndexOperation) -> bool {
        let AlterIndexOperation::RenameIndex { index_name } = operation;
        self.rename_constraint(&object(name), &object(index_name))
    }

    /// `DROP INDEX`: the index named `name`, on `table` when MySQL names it, else on any table.
    pub(super) fn drop_index(&mut self, name: &str, table: Option<&str>, if_exists: bool, line: usize) -> bool {
        let table = table
            .map(str::to_owned)
            .or_else(|| self.index(name).map(|(table, _)| self.schema.tables[table].name.clone()));
        match table {
            Some(table) if self.excluded(&table) => true,
            Some(table) => self.drop_constraint(&table, name, if_exists, line),
            None => {
                if !if_exists {
                    self.note(line, format!("drops index {name}, which doesn't exist"));
                }
                true
            }
        }
    }
}
