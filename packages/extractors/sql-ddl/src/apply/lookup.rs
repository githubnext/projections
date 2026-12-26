//! Finding an index by its name: in its schema, on its table where the dialect names indexes per table, and in
//! Oracle by its owner.

use super::Applier;
use crate::dialect::Dialect;
use crate::names::{split, unquoted};
use crate::schema::{Constraint, Table, same};

impl<'x, 's, 'a> Applier<'x, 's, 'a> {
    /// The table and position of the index named `name` (`ix`, or `audit.ix` in another schema), on the table `on` when
    /// given (see [`Self::index`]).
    pub(super) fn index_named(&self, name: &str, on: Option<&str>) -> Option<(usize, usize)> {
        let (schema, local) = split(name);
        self.index(schema, &unquoted(local), on)
    }

    /// The table and position of the index named `name`: on the table `on` when given, else on a table of `schema` (the
    /// default schema when `None`). An index is any key or constraint but a check; a unique or primary key's index has
    /// its name.
    pub(super) fn index(&self, schema: Option<&str>, name: &str, on: Option<&str>) -> Option<(usize, usize)> {
        if self.dialect == Dialect::Oracle && on.is_none() {
            return self.owned_index(schema, name);
        }
        let in_schema = |table: &str| match (split(table).0, schema) {
            (None, None) => true,
            (Some(a), Some(b)) => self.schema.same(a, b),
            _ => false,
        };
        self.schema.tables.iter().enumerate().find_map(|(at, table)| {
            let candidate = match on {
                Some(on) => self.schema.same(&table.name, on),
                None => in_schema(&table.name),
            };
            let named = |c: &Constraint| {
                c.kind != "check"
                    && match self.dialect {
                        Dialect::Postgres => drop_matches(c, &table.name, name, table.case_insensitive),
                        _ => c.name.as_deref().is_some_and(|n| table.same(n, name)),
                    }
            };
            candidate
                .then(|| table.constraints.iter().position(named))
                .flatten()
                .map(|index| (at, index))
        })
    }

    /// Oracle's index named `name` that `schema` owns, on whichever table. A name without its owner is the current
    /// user's, or, for a key declared with its table (not one `CREATE INDEX` made), its table's owner's.
    fn owned_index(&self, schema: Option<&str>, name: &str) -> Option<(usize, usize)> {
        let same_schema = |a: Option<&str>| match (a, schema) {
            (None, None) => true,
            (Some(a), Some(b)) => self.schema.same(a, b),
            _ => false,
        };
        // The first index named `name` on any table, of an owner `owned` accepts: its table, it, and the owner it's
        // named with.
        let find = |owned: &dyn Fn(&Table, &Constraint, Option<&str>) -> bool| {
            self.schema.tables.iter().enumerate().find_map(|(at, table)| {
                let named = |c: &Constraint| {
                    c.kind != "check"
                        && c.name.as_deref().is_some_and(|n| {
                            let (owner, local) = split(n);
                            owned(table, c, owner) && table.same(&unquoted(local), name)
                        })
                };
                table.constraints.iter().position(named).map(|index| (at, index))
            })
        };
        find(&|_, _, owner| same_schema(owner))
            .or_else(|| find(&|table, c, owner| owner.is_none() && c.kind != "index" && same_schema(split(&table.name).0)))
    }
}

/// PostgreSQL names a primary key declared without a name `<table>_pkey`.
pub(super) fn drop_matches(constraint: &Constraint, table: &str, name: &str, case_insensitive: bool) -> bool {
    match &constraint.name {
        Some(stored) => same(stored, name, case_insensitive),
        None => constraint.kind == "primary-key" && name == format!("{}_pkey", unquoted(split(table).1)),
    }
}
