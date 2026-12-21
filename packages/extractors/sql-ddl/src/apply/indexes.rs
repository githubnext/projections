//! `CREATE INDEX`, and the drops and renames of indexes and constraints.

use super::Applier;
use crate::dialect::Dialect;
use crate::names::{qualify, quoted, split, unquoted};
use crate::schema::{Constraint, same};
use serde_json::json;
use sqlparser::ast::{AlterIndexOperation, CreateIndex, IndexType, ObjectName};
use sqlparser::keywords::Keyword;

impl<'x, 's, 'a> Applier<'x, 's, 'a> {
    /// `CREATE INDEX`: an index of its table, in its table's schema, but in Oracle, where it's its owner's.
    pub(super) fn create_index(&mut self, index: &CreateIndex) -> bool {
        let written = index.name.as_ref().map(|name| self.name(name));
        let (schema, local) = written.as_deref().map_or((None, None), |name| {
            let (schema, local) = split(name);
            (schema, Some(unquoted(local).into_owned()))
        });
        let oracle = self.dialect == Dialect::Oracle;
        // Oracle's index is named as written, with its owner when the statement names one: `s1.ix` and `s2.ix` are two.
        let name = if oracle { written.clone() } else { local.clone() };
        let mut table = self.name(&index.table_name);
        // SQLite qualifies the index, not its table: `CREATE INDEX aux.ix ON t (c)` is on `aux.t`.
        if self.dialect == Dialect::Sqlite && split(&table).0.is_none() {
            table = qualify(schema, &table);
        }
        if self.excluded(&table) {
            return true;
        }
        let tokens = self.tokens();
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
        let Some(table) = self.schema.table(&table).map(|t| t.name.clone()) else {
            return false;
        };
        // MySQL and SQL Server name indexes per table; the others per schema: Oracle's owner's, else the table's.
        let on = matches!(self.dialect, Dialect::Mysql | Dialect::MsSql).then_some(table.as_str());
        let owner = if oracle { schema } else { split(&table).0 };
        let existing = local.as_ref().and_then(|local| self.index(owner, local, on));
        if existing.is_some() && index.if_not_exists {
            return true;
        }
        if let Some((at, index)) = existing {
            // The existing one by the name it has, which in Oracle may be without its owner.
            let existing = &self.schema.tables[at];
            let (owner, stored) = (existing.name.clone(), existing.constraints[index].name.clone().unwrap_or_default());
            let name = name.clone().unwrap_or_default();
            self.note(
                line,
                format!("creates index {name}, which already exists; the new definition replaces it"),
            );
            self.drop_constraint(&owner, &stored, true, line);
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

    /// Drops the constraint, index or foreign key of `table` named `name`, a constraint's name being its table's own.
    /// PostgreSQL names a primary key declared without a name `<table>_pkey`.
    pub(super) fn drop_constraint(&mut self, table: &str, name: &str, if_exists: bool, line: usize) -> bool {
        let Some(at) = self.schema.find(table) else { return true };
        let case_insensitive = self.schema.tables[at].case_insensitive;
        let (owner, ci_tables) = (self.schema.tables[at].name.clone(), self.schema.case_insensitive);
        let named = |n: Option<&str>| n.is_some_and(|n| same(n, name, case_insensitive));
        let before = self.schema.foreign_keys.len();
        self.schema
            .foreign_keys
            .retain(|key| !(same(&key.from, &owner, ci_tables) && named(key.name.as_deref())));
        let mut dropped = self.schema.foreign_keys.len() != before;
        let target = &mut self.schema.tables[at];
        let before = target.constraints.len();
        let unnamed_key = format!("{}_pkey", unquoted(split(&owner).1));
        target.constraints.retain(|c| {
            let primary = c.kind == "primary-key" && c.name.is_none() && name == unnamed_key;
            !named(c.name.as_deref()) && !primary
        });
        // SQL Server's default constraints.
        for column in &mut target.columns {
            if column.default.as_ref().is_some_and(|d| named(d.name.as_deref())) {
                column.default = None;
                dropped = true;
            }
        }
        if !target.constraints.iter().any(|c| c.kind == "primary-key") {
            for column in &mut target.columns {
                column.primary_key = false;
            }
        }
        dropped |= target.constraints.len() != before;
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

    /// `ALTER TABLE <table> RENAME CONSTRAINT`: the constraint of `table` named `from`, a foreign key or another; the
    /// same name on another table, or an index's, is another's.
    pub(super) fn rename_constraint(&mut self, table: &str, from: &str, to: &str) -> bool {
        let Some(at) = self.schema.find(table) else { return false };
        let ci_tables = self.schema.case_insensitive;
        let (owner, case_insensitive) = (self.schema.tables[at].name.clone(), self.schema.tables[at].case_insensitive);
        let key = self
            .schema
            .foreign_keys
            .iter_mut()
            .find(|key| same(&key.from, &owner, ci_tables) && key.name.as_deref().is_some_and(|n| same(n, from, case_insensitive)));
        if let Some(key) = key {
            key.name = Some(to.to_owned());
            return true;
        }
        match self.schema.tables[at].constraint_mut(from) {
            Some(constraint) => {
                constraint.name = Some(to.to_owned());
                true
            }
            None => false,
        }
    }

    /// `ALTER INDEX ... RENAME TO`: the index alone, never a foreign key, which has no index of its own.
    pub(super) fn alter_index(&mut self, name: &ObjectName, operation: &AlterIndexOperation) -> bool {
        let AlterIndexOperation::RenameIndex { index_name } = operation;
        let to = self.name(index_name);
        let to = unquoted(split(&to).1).into_owned();
        let Some((table, at)) = self.index_named(&self.name(name), None) else {
            return false;
        };
        let constraint = &mut self.schema.tables[table].constraints[at];
        // An Oracle index is named as written, and one named with its owner stays its owner's.
        constraint.name = Some(match self.dialect {
            Dialect::Oracle => qualify(constraint.name.as_deref().and_then(|n| split(n).0), &quoted(&to)),
            _ => to,
        });
        true
    }

    /// `DROP INDEX`: the index named `name`, on `table` when MySQL or SQL Server names it, else in its schema.
    pub(super) fn drop_index(&mut self, name: &str, table: Option<&str>, if_exists: bool, line: usize) -> bool {
        // The index's table and the name it has there.
        let found = self.index_named(name, table).map(|(at, index)| {
            let table = &self.schema.tables[at];
            (table.name.clone(), table.constraints[index].name.clone().unwrap_or_default())
        });
        let local = || unquoted(split(name).1).into_owned();
        match found.or_else(|| table.map(|table| (table.to_owned(), local()))) {
            Some((table, _)) if self.excluded(&table) => true,
            Some((table, index)) => self.drop_constraint(&table, &index, if_exists, line),
            None => {
                if !if_exists && !table.is_some_and(|t| self.excluded(t)) {
                    self.note(line, format!("drops index {name}, which doesn't exist"));
                }
                true
            }
        }
    }
}
