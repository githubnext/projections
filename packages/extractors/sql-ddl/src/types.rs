//! Types: the columns whose type the dialect doesn't have and no statement declares, which is most often a typo that
//! still parses (`ADD COLUM oops` adds a column `colum` of type `oops`). [`unknown`] finds them; the
//! [`crate::STAGE_TYPES`] stage reports them.
//!
//! It is careful not to report a type the database may have from elsewhere, so a real schema stays quiet:
//!
//! - Only PostgreSQL and MySQL are checked, and only when the dialect was chosen or the files' syntax shows it, never
//!   when it is assumed. SQLite takes any name as a type; SQL Server's and Oracle's are not checked.
//! - Only a type the parser keeps by name is checked: one it reads as its own (`varchar(20)`, `timestamp with time
//!   zone`) is the dialect's. A schema-qualified name (other than `pg_catalog`'s) or a quoted one is taken as declared
//!   elsewhere.
//! - A type is declared by `CREATE TYPE` or `CREATE DOMAIN` anywhere in the files' text, a `DO` block's included, by an
//!   enum, by a table or view (PostgreSQL's row types), by a widely used extension whether or not the files create it,
//!   or by name in [`crate::Database::types`] (`inputs.types`). A file that creates an extension this list doesn't know
//!   turns the check off.

use crate::dialect::Dialect;
use crate::schema::Schema;
use sqlparser::ast::{ArrayElemTypeDef, DataType, ObjectName, ObjectNamePart};
use std::collections::BTreeSet;

/// PostgreSQL's own types, by every name it takes, lower-cased: those the parser keeps by name are among them.
pub const POSTGRES: &[&str] = &[
    "smallint",
    "int2",
    "integer",
    "int",
    "int4",
    "bigint",
    "int8",
    "decimal",
    "dec",
    "numeric",
    "real",
    "float",
    "float4",
    "float8",
    "double",
    "smallserial",
    "serial2",
    "serial",
    "serial4",
    "bigserial",
    "serial8",
    "money",
    "character",
    "char",
    "bpchar",
    "nchar",
    "varchar",
    "text",
    "name",
    "bytea",
    "timestamp",
    "timestamptz",
    "date",
    "time",
    "timetz",
    "interval",
    "boolean",
    "bool",
    "point",
    "line",
    "lseg",
    "box",
    "path",
    "polygon",
    "circle",
    "cidr",
    "inet",
    "macaddr",
    "macaddr8",
    "bit",
    "varbit",
    "tsvector",
    "tsquery",
    "gtsvector",
    "regconfig",
    "regdictionary",
    "uuid",
    "xml",
    "json",
    "jsonb",
    "jsonpath",
    "int4range",
    "int8range",
    "numrange",
    "tsrange",
    "tstzrange",
    "daterange",
    "int4multirange",
    "int8multirange",
    "nummultirange",
    "tsmultirange",
    "tstzmultirange",
    "datemultirange",
    "oid",
    "regclass",
    "regcollation",
    "regnamespace",
    "regoper",
    "regoperator",
    "regproc",
    "regprocedure",
    "regrole",
    "regtype",
    "xid",
    "xid8",
    "cid",
    "tid",
    "pg_lsn",
    "pg_snapshot",
    "txid_snapshot",
    "refcursor",
    "aclitem",
    "int2vector",
    "oidvector",
    "pg_node_tree",
    "pg_ndistinct",
    "pg_dependencies",
    "pg_mcv_list",
    "record",
    "unknown",
    "void",
    "trigger",
    "event_trigger",
    "cstring",
    "internal",
    "anyelement",
    "anyarray",
    "anynonarray",
    "anyenum",
    "anyrange",
    "anymultirange",
    "anycompatible",
    "anycompatiblearray",
    "anycompatiblenonarray",
    "anycompatiblerange",
    "anycompatiblemultirange",
    "language_handler",
    "fdw_handler",
    "index_am_handler",
    "tsm_handler",
    "table_am_handler",
];

/// The column types of widely used PostgreSQL extensions, known whether or not the files create the extension: a
/// database often has them from its provider or its setup.
pub const POSTGRES_EXTENSION_TYPES: &[&str] = &[
    // citext, hstore, ltree, lo
    "citext",
    "hstore",
    "ltree",
    "lquery",
    "ltxtquery",
    "lo",
    // PostGIS
    "geometry",
    "geography",
    "box2d",
    "box3d",
    "raster",
    "topogeometry",
    // pgvector
    "vector",
    "halfvec",
    "sparsevec",
    // cube, earthdistance, seg, isn
    "cube",
    "earth",
    "seg",
    "isbn",
    "isbn13",
    "ismn",
    "ismn13",
    "issn",
    "issn13",
    "ean13",
    "upc",
];

/// The PostgreSQL extensions whose column types are all in [`POSTGRES_EXTENSION_TYPES`], or that add none: a file
/// that creates any other turns the check off, as its types are unknown here.
pub const POSTGRES_EXTENSIONS: &[&str] = &[
    "plpgsql",
    "pgcrypto",
    "uuid-ossp",
    "pg_trgm",
    "btree_gin",
    "btree_gist",
    "unaccent",
    "fuzzystrmatch",
    "pg_stat_statements",
    "tablefunc",
    "intarray",
    "dblink",
    "postgres_fdw",
    "file_fdw",
    "citext",
    "hstore",
    "ltree",
    "lo",
    "postgis",
    "postgis_topology",
    "postgis_raster",
    "postgis_tiger_geocoder",
    "postgis_sfcgal",
    "address_standardizer",
    "vector",
    "cube",
    "earthdistance",
    "seg",
    "isn",
    "pgrowlocks",
    "pg_buffercache",
    "pgstattuple",
    "pg_prewarm",
    "pg_visibility",
    "pg_walinspect",
    "pg_freespacemap",
    "amcheck",
    "bloom",
    "moddatetime",
    "insert_username",
    "autoinc",
    "tcn",
    "sslinfo",
    "pg_cron",
    "pg_partman",
    "pgaudit",
    "pg_repack",
    "timescaledb",
    "pg_stat_monitor",
];

/// MySQL's and MariaDB's types, by every name they take, lower-cased. Neither has types of a user's own.
pub const MYSQL: &[&str] = &[
    "bit",
    "tinyint",
    "smallint",
    "mediumint",
    "middleint",
    "int",
    "integer",
    "bigint",
    "int1",
    "int2",
    "int3",
    "int4",
    "int8",
    "decimal",
    "dec",
    "numeric",
    "fixed",
    "float",
    "float4",
    "float8",
    "double",
    "real",
    "bool",
    "boolean",
    "serial",
    "date",
    "datetime",
    "timestamp",
    "time",
    "year",
    "char",
    "character",
    "nchar",
    "varchar",
    "varcharacter",
    "nvarchar",
    "national",
    "binary",
    "varbinary",
    "tinyblob",
    "blob",
    "mediumblob",
    "longblob",
    "tinytext",
    "text",
    "mediumtext",
    "longtext",
    "long",
    "enum",
    "set",
    "json",
    "geometry",
    "point",
    "linestring",
    "polygon",
    "multipoint",
    "multilinestring",
    "multipolygon",
    "geometrycollection",
    "geomcollection",
    "vector",
    "uuid",
    "inet4",
    "inet6",
];

/// The types `dialect` has of its own, or `None` when it isn't checked.
pub fn builtins(dialect: Dialect) -> Option<&'static [&'static str]> {
    match dialect {
        Dialect::Postgres => Some(POSTGRES),
        Dialect::Mysql => Some(MYSQL),
        Dialect::Sqlite | Dialect::MsSql | Dialect::Oracle => None,
    }
}

/// A column whose type isn't known: its table, its name, the type as named, and where it was declared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unknown {
    pub table: String,
    pub column: String,
    pub type_name: String,
    pub source: String,
    pub line: usize,
}

/// The names the files' text declares as types: each `CREATE [OR REPLACE] TYPE` and `CREATE DOMAIN`, with or without
/// `IF NOT EXISTS`, wherever it is (a `DO` block's or a function's body included), lower-cased and without its schema.
/// A name in a comment counts too, which only keeps a type from being reported.
pub fn declared<'a>(sources: impl IntoIterator<Item = &'a str>) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for source in sources {
        let words = words(source);
        for at in 0..words.len() {
            if !words[at].eq_ignore_ascii_case("create") {
                continue;
            }
            let mut next = at + 1;
            if words.get(next).is_some_and(|w| w.eq_ignore_ascii_case("or"))
                && words.get(next + 1).is_some_and(|w| w.eq_ignore_ascii_case("replace"))
            {
                next += 2;
            }
            if !words
                .get(next)
                .is_some_and(|w| w.eq_ignore_ascii_case("type") || w.eq_ignore_ascii_case("domain"))
            {
                continue;
            }
            next += 1;
            if words.get(next).is_some_and(|w| w.eq_ignore_ascii_case("if"))
                && words.get(next + 1).is_some_and(|w| w.eq_ignore_ascii_case("not"))
                && words.get(next + 2).is_some_and(|w| w.eq_ignore_ascii_case("exists"))
            {
                next += 3;
            }
            if let Some(name) = words.get(next) {
                let last = name.rsplit('.').next().unwrap_or(name).trim_matches(['"', '`']);
                names.insert(last.to_ascii_lowercase());
            }
        }
    }
    names
}

/// `text` as words: runs of letters, digits, `_`, `$`, `.` and quoted names (`"Mood"`, `public."Mood"`).
fn words(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let start = at;
        while at < bytes.len() && (word_byte(bytes[at]) || bytes[at] == b'"') {
            if bytes[at] == b'"' {
                at += 1;
                while at < bytes.len() && bytes[at] != b'"' {
                    at += 1;
                }
            }
            at += 1;
        }
        if at > start {
            found.push(&text[start..at.min(bytes.len())]);
        } else {
            at += 1;
        }
    }
    found
}

fn word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$' | b'.') || !byte.is_ascii()
}

/// The name of a type the parser kept by name, an array's element's included, when it is one this check reads: not
/// quoted, and in no schema but `pg_catalog`.
fn checked_name(data_type: &DataType) -> Option<String> {
    match data_type {
        DataType::Custom(name, _) => plain(name),
        DataType::Array(
            ArrayElemTypeDef::AngleBracket(element)
            | ArrayElemTypeDef::SquareBracket(element, _)
            | ArrayElemTypeDef::Parenthesis(element)
            | ArrayElemTypeDef::ParenthesisNotNull(element)
            | ArrayElemTypeDef::Qualified(element, _),
        ) => checked_name(element),
        _ => None,
    }
}

fn plain(name: &ObjectName) -> Option<String> {
    let identifiers: Vec<_> = name
        .0
        .iter()
        .map(|part| match part {
            ObjectNamePart::Identifier(ident) => Some(ident),
            _ => None,
        })
        .collect::<Option<_>>()?;
    let (last, schema) = identifiers.split_last()?;
    let catalog = matches!(schema, [only] if only.quote_style.is_none() && only.value.eq_ignore_ascii_case("pg_catalog"));
    if last.quote_style.is_some() || !(schema.is_empty() || catalog) {
        return None;
    }
    Some(last.value.to_ascii_lowercase())
}

/// The columns of `schema`'s tables whose type `dialect` doesn't have and nothing declares: not one of its
/// [`builtins`], nor in `declared` (the files' [`declared`] names and any more the database has), nor an enum, a
/// table or a view of `schema`. Empty when `dialect` isn't checked, or a file creates an extension whose types aren't
/// known here. In the order the tables and their columns are.
pub fn unknown(schema: &Schema, dialect: Dialect, declared: &BTreeSet<String>) -> Vec<Unknown> {
    let Some(builtins) = builtins(dialect) else {
        return Vec::new();
    };
    let postgres = dialect == Dialect::Postgres;
    if postgres
        && schema
            .extensions
            .iter()
            .any(|extension| !POSTGRES_EXTENSIONS.contains(&extension.name.to_ascii_lowercase().as_str()))
    {
        return Vec::new();
    }
    let last = |name: &str| name.rsplit('.').next().unwrap_or(name).to_ascii_lowercase();
    let mut known: BTreeSet<String> = builtins.iter().map(|name| (*name).to_owned()).collect();
    if postgres {
        known.extend(POSTGRES_EXTENSION_TYPES.iter().map(|name| (*name).to_owned()));
        known.extend(schema.tables.iter().map(|table| last(&table.name)));
    }
    known.extend(schema.enums.iter().map(|item| last(&item.name)));
    known.extend(declared.iter().cloned());
    let mut found = Vec::new();
    for table in schema.tables.iter().filter(|table| !table.view) {
        for column in &table.columns {
            let Some(name) = checked_name(&column.data_type) else { continue };
            // An array type's internal name (`_int4`) is its element's.
            let element = name.strip_prefix('_').unwrap_or(&name);
            if known.contains(&name) || known.contains(element) {
                continue;
            }
            found.push(Unknown {
                table: table.name.clone(),
                column: column.name.clone(),
                type_name: name,
                source: column.origin.source.clone(),
                line: column.origin.line,
            });
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Rules, read};

    fn unknown_in(sql: &str, dialect: Dialect) -> Vec<(String, String)> {
        let schema = read(&[("schema.sql".to_owned(), sql.to_owned())], dialect, &Rules::default());
        unknown(&schema, dialect, &declared([sql]))
            .into_iter()
            .map(|u| (format!("{}.{}", u.table, u.column), u.type_name))
            .collect()
    }

    #[test]
    fn a_misspelt_add_column_is_a_column_of_an_unknown_type() {
        let sql = "CREATE TABLE orders (id uuid PRIMARY KEY, created_at timestamptz NOT NULL);\n\
                   ALTER TABLE orders ADD COLUMN notes text;\n\
                   ALTER TABLE orders ADD COLUM oops;";
        assert_eq!(unknown_in(sql, Dialect::Postgres), [("orders.colum".to_owned(), "oops".to_owned())]);
    }

    #[test]
    fn the_dialects_own_types_and_those_the_files_declare_are_known() {
        let sql = r#"
            CREATE TYPE mood AS ENUM ('ok', 'sad');
            CREATE TYPE address AS (street text, city text);
            CREATE DOMAIN email AS text CHECK (VALUE LIKE '%@%');
            DO $$ BEGIN CREATE TYPE status AS ENUM ('open', 'closed'); EXCEPTION WHEN duplicate_object THEN null; END $$;
            CREATE TABLE people (
              id bigserial PRIMARY KEY, a int4, b inet, c tsvector, d int4range, e money, f mood, g address,
              h email, i status[], j citext, k geometry(Point, 4326), l vector(3), m pg_catalog.int8, n "Custom",
              o other_schema.thing, p jsonb, q macaddr8, r xid8, s _int4
            );
            CREATE TABLE pets (owner people, kind mood);
        "#;
        assert_eq!(unknown_in(sql, Dialect::Postgres), Vec::<(String, String)>::new());
    }

    #[test]
    fn a_misspelt_type_is_unknown_in_mysql_too() {
        let sql = "CREATE TABLE t (id int AUTO_INCREMENT PRIMARY KEY, a mediumtext, b year, c geometry, d intt);";
        assert_eq!(unknown_in(sql, Dialect::Mysql), [("t.d".to_owned(), "intt".to_owned())]);
    }

    #[test]
    fn sqlite_sql_server_and_oracle_are_not_checked() {
        for dialect in [Dialect::Sqlite, Dialect::MsSql, Dialect::Oracle] {
            assert_eq!(unknown_in("CREATE TABLE t (a whatever);", dialect), Vec::<(String, String)>::new());
        }
    }

    #[test]
    fn an_extension_whose_types_arent_known_turns_the_check_off() {
        let sql = "CREATE EXTENSION IF NOT EXISTS pg_hashids; CREATE TABLE t (a hashid);";
        assert_eq!(unknown_in(sql, Dialect::Postgres), Vec::<(String, String)>::new());
        let sql = "CREATE EXTENSION IF NOT EXISTS pgcrypto; CREATE TABLE t (a hashid);";
        assert_eq!(unknown_in(sql, Dialect::Postgres), [("t.a".to_owned(), "hashid".to_owned())]);
    }

    #[test]
    fn declared_names_are_read_from_any_create_type_or_domain() {
        let names = declared([
            "create or replace type \"Status\" as enum ('a'); CREATE DOMAIN IF NOT EXISTS billing.cents AS bigint;\n\
             -- CREATE TYPE commented",
        ]);
        assert_eq!(
            names,
            BTreeSet::from(["status".to_owned(), "cents".to_owned(), "commented".to_owned()])
        );
    }
}
