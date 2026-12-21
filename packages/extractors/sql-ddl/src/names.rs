//! Names of tables, views and indexes as each dialect reads them: written without the dialect's own default schema,
//! with a quoted identifier that holds a dot kept as one name.
//!
//! [`Script::parse`](crate::Script::parse) folds unquoted identifiers as PostgreSQL and Oracle store them, so a name
//! here is what the database stores; two names are the same name when they're equal, or, in a dialect that matches
//! names in any case, equal in any case ([`crate::schema::same`]).

use crate::dialect::Dialect;
use sqlparser::ast::{Ident, ObjectName, ObjectNamePart};
use std::borrow::Cow;

/// A table's, view's or index's name in `dialect`: its parts joined by dots, without the dialect's own default schema
/// (PostgreSQL's `public`, SQL Server's `dbo`, SQLite's `main`), and with a part that holds a dot or a double quote
/// quoted: `billing.invoices`, `invoices`, and SQLite's `"main.users"`, which is one name, not `users` in `main`.
pub fn name(dialect: Dialect, name: &ObjectName) -> String {
    let parts: Vec<Ident> = name
        .0
        .iter()
        .map(|part| match part {
            ObjectNamePart::Identifier(ident) => ident.clone(),
            other => Ident::new(other.to_string()),
        })
        .collect();
    of(dialect, &parts)
}

/// The name of the identifiers `parts`, read in `dialect` (see [`name`]).
pub fn of(dialect: Dialect, parts: &[Ident]) -> String {
    let parts = match parts {
        [schema, local] if default_schema(dialect, schema) => std::slice::from_ref(local),
        _ => parts,
    };
    parts.iter().map(|part| quoted(&part.value)).collect::<Vec<_>>().join(".")
}

/// Whether `schema` is `dialect`'s own default schema, which names leave out: in any case where the dialect matches
/// names in any case, or where the parser didn't fold an unquoted name (a dump read as written).
fn default_schema(dialect: Dialect, schema: &Ident) -> bool {
    let Some(default) = dialect.default_schema() else {
        return false;
    };
    let any_case = dialect.case_insensitive_tables() || schema.quote_style.is_none();
    schema.value == default || any_case && schema.value.eq_ignore_ascii_case(default)
}

/// One identifier as a part of a name: as it is, or double-quoted (a double quote in it doubled) when it holds a dot or
/// a double quote, so a name splits back into the parts it was made of.
pub fn quoted(part: &str) -> Cow<'_, str> {
    if part.contains(['.', '"']) {
        Cow::Owned(format!("\"{}\"", part.replace('"', "\"\"")))
    } else {
        Cow::Borrowed(part)
    }
}

/// A part of a name as the identifier it is: without the double quotes [`quoted`] adds.
pub fn unquoted(part: &str) -> Cow<'_, str> {
    match part.strip_prefix('"').and_then(|inner| inner.strip_suffix('"')) {
        Some(inner) => Cow::Owned(inner.replace("\"\"", "\"")),
        None => Cow::Borrowed(part),
    }
}

/// A name's schema, if it names one, and the rest: `audit.events` is `audit` and `events`, `"main.users"` has no
/// schema.
pub fn split(name: &str) -> (Option<&str>, &str) {
    let mut quoted = false;
    let mut last = None;
    for (at, character) in name.char_indices() {
        match character {
            '"' => quoted = !quoted,
            '.' if !quoted => last = Some(at),
            _ => {}
        }
    }
    match last {
        Some(at) => (Some(&name[..at]), &name[at + 1..]),
        None => (None, name),
    }
}

/// The name `local` in `schema`, or alone when there's none.
pub fn qualify(schema: Option<&str>, local: &str) -> String {
    match schema {
        Some(schema) => format!("{schema}.{local}"),
        None => local.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(dialect: Dialect, parts: &[(&str, bool)]) -> String {
        let parts: Vec<Ident> = parts
            .iter()
            .map(|(value, quoted)| match quoted {
                true => Ident::with_quote('"', *value),
                false => Ident::new(*value),
            })
            .collect();
        of(dialect, &parts)
    }

    #[test]
    fn leaves_out_only_the_dialect_s_own_default_schema() {
        assert_eq!(named(Dialect::Postgres, &[("public", false), ("users", false)]), "users");
        assert_eq!(named(Dialect::Postgres, &[("dbo", false), ("users", false)]), "dbo.users");
        assert_eq!(named(Dialect::Postgres, &[("PUBLIC", true), ("users", false)]), "PUBLIC.users");
        assert_eq!(named(Dialect::MsSql, &[("DBO", true), ("Orders", true)]), "Orders");
        assert_eq!(named(Dialect::MsSql, &[("public", false), ("Orders", false)]), "public.Orders");
        assert_eq!(named(Dialect::Sqlite, &[("MAIN", false), ("users", false)]), "users");
        assert_eq!(named(Dialect::Mysql, &[("main", false), ("users", false)]), "main.users");
    }

    #[test]
    fn keeps_a_quoted_name_with_a_dot_whole() {
        let quoted = named(Dialect::Sqlite, &[("main.users", true)]);
        assert_eq!(quoted, "\"main.users\"");
        assert_eq!(split(&quoted), (None, quoted.as_str()));
        assert_eq!(unquoted(&quoted), "main.users");
        let qualified = named(Dialect::Postgres, &[("audit", false), ("a\"b.c", true)]);
        assert_eq!(qualified, "audit.\"a\"\"b.c\"");
        assert_eq!(split(&qualified), (Some("audit"), "\"a\"\"b.c\""));
        assert_eq!(unquoted(split(&qualified).1), "a\"b.c");
    }
}
