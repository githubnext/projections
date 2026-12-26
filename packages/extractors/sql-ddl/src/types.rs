//! Types: the columns whose type the dialect doesn't have and no statement declares, which is most often a typo that
//! still parses (`ADD COLUM oops` adds a column `colum` of type `oops`). [`unknown`] finds them; the
//! [`crate::STAGE_TYPES`] stage reports them.
//!
//! It is careful not to report a type the database may have from elsewhere, so a real schema stays quiet:
//!
//! - Only PostgreSQL and MySQL are checked, and only when the dialect was chosen or the files' syntax shows it by a
//!   signal only it writes (not one of [`SHARED_SIGNALS`]), never when it is assumed. SQLite takes any name as a type; SQL Server's and Oracle's are not checked.
//! - Only a type the parser keeps by name is checked: one it reads as its own (`varchar(20)`, `timestamp with time
//!   zone`) is the dialect's. A schema-qualified name (other than `pg_catalog`'s) or a quoted one is taken as declared
//!   elsewhere.
//! - A type is declared by `CREATE TYPE` or `CREATE DOMAIN` anywhere in the files' text, a `DO` block's included, by an
//!   enum, by a table or view (PostgreSQL's row types), by a widely used extension whether or not the files create it,
//!   or by name in the types stage's names ([`crate::types_stage`], `inputs.types`). A file that creates an extension this list doesn't know
//!   (in a `DO` block too) turns the check off.

use crate::dialect::Dialect;
use crate::schema::Schema;
use sqlparser::ast::{ArrayElemTypeDef, DataType, ObjectName, ObjectNamePart};
use std::collections::BTreeSet;

mod declarations;
mod names;
mod tokens;

pub use declarations::{Declarations, declarations};
pub use names::{MYSQL, POSTGRES, POSTGRES_EXTENSION_TYPES, POSTGRES_EXTENSIONS};

/// Dialect signals ([`crate::Detection::signals`]) other dialects write too: `DOUBLE PRECISION` (SQL Server, SQLite,
/// Redshift), `SERIAL` (MySQL) and backtick-quoted names (SQLite, MariaDB). Detection may count them, but the check runs
/// only when the files show a signal that isn't one of these, or the dialect is chosen.
pub const SHARED_SIGNALS: [&str; 3] = ["DOUBLE PRECISION", " SERIAL", "`"];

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
/// [`builtins`], nor in `declared.types` (the files' [`declarations`] and any more the database has), nor an enum, a
/// table or a view of `schema`. Empty when `dialect` isn't checked, or `schema` or `declared` has an extension whose
/// types aren't known here. In the order the tables and their columns are, each where its type was last set.
pub fn unknown(schema: &Schema, dialect: Dialect, declared: &Declarations) -> Vec<Unknown> {
    let Some(builtins) = builtins(dialect) else {
        return Vec::new();
    };
    let postgres = dialect == Dialect::Postgres;
    let mut extensions = schema
        .extensions
        .iter()
        .map(|extension| extension.name.as_str())
        .chain(declared.extensions.iter().map(String::as_str));
    if postgres && extensions.any(|extension| !POSTGRES_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())) {
        return Vec::new();
    }
    let last = |name: &str| name.rsplit('.').next().unwrap_or(name).to_ascii_lowercase();
    let mut known: BTreeSet<String> = builtins.iter().map(|name| (*name).to_owned()).collect();
    if postgres {
        known.extend(POSTGRES_EXTENSION_TYPES.iter().map(|name| (*name).to_owned()));
        known.extend(schema.tables.iter().map(|table| last(&table.name)));
        known.extend(declared.relations.iter().cloned());
    }
    known.extend(schema.enums.iter().map(|item| last(&item.name)));
    known.extend(declared.types.iter().cloned());
    let mut found = Vec::new();
    for table in schema.tables.iter().filter(|table| !table.view) {
        for column in &table.columns {
            let Some(name) = checked_name(&column.data_type) else { continue };
            // In PostgreSQL an array type's internal name (`_int4`) is its element's.
            let element = name.strip_prefix('_').filter(|_| postgres);
            if known.contains(&name) || element.is_some_and(|element| known.contains(element)) {
                continue;
            }
            found.push(Unknown {
                table: table.name.clone(),
                column: column.name.clone(),
                type_name: name,
                source: column.type_origin().source.clone(),
                line: column.type_origin().line,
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
        unknown(&schema, dialect, &declarations([sql]))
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
    fn declarations_are_read_past_comments_spacing_and_schemas() {
        let found = declarations([
            "create or replace type \"Status\" as enum ('a'); CREATE DOMAIN IF NOT EXISTS billing . cents AS bigint;\n\
             CREATE /* idempotent */ DOMAIN public.email AS text; -- CREATE TYPE commented\n\
             DO $$ BEGIN CREATE EXTENSION IF NOT EXISTS \"pg_hashids\"; END $$;",
        ]);
        assert_eq!(
            found.types,
            BTreeSet::from(["status".to_owned(), "cents".to_owned(), "email".to_owned()])
        );
        assert_eq!(found.extensions, BTreeSet::from(["pg_hashids".to_owned()]));
    }

    #[test]
    fn an_unknown_extension_created_in_a_do_block_turns_the_check_off_too() {
        let sql = "DO $$ BEGIN CREATE EXTENSION IF NOT EXISTS pg_hashids; END $$; CREATE TABLE t (a hashid);";
        assert_eq!(unknown_in(sql, Dialect::Postgres), Vec::<(String, String)>::new());
    }

    #[test]
    fn only_postgresql_names_an_array_type_by_its_element() {
        assert_eq!(
            unknown_in("CREATE TABLE t (id int, a _int);", Dialect::Mysql),
            [("t.a".to_owned(), "_int".to_owned())]
        );
    }

    #[test]
    fn a_column_retyped_later_is_reported_where_its_type_was_set() {
        let files = [
            (
                "001.sql".to_owned(),
                "CREATE TABLE orders (id bigint, notes text, created timestamptz);".to_owned(),
            ),
            (
                "002.sql".to_owned(),
                "\nALTER TABLE orders ALTER COLUMN notes TYPE varchr(20);".to_owned(),
            ),
        ];
        let schema = read(&files, Dialect::Postgres, &Rules::default());
        let found = unknown(&schema, Dialect::Postgres, &Declarations::default());
        assert_eq!(
            found
                .iter()
                .map(|u| (u.source.as_str(), u.line, u.type_name.as_str()))
                .collect::<Vec<_>>(),
            [("002.sql", 2, "varchr")]
        );
        let mysql = [
            (
                "001.sql".to_owned(),
                "CREATE TABLE orders (id int AUTO_INCREMENT PRIMARY KEY, notes text);".to_owned(),
            ),
            (
                "002.sql".to_owned(),
                "\n\nALTER TABLE orders\n  MODIFY id int,\n  MODIFY notes varchr(20);".to_owned(),
            ),
        ];
        let schema = read(&mysql, Dialect::Mysql, &Rules::default());
        let found = unknown(&schema, Dialect::Mysql, &Declarations::default());
        assert_eq!(
            found
                .iter()
                .map(|u| (u.source.as_str(), u.line, u.type_name.as_str()))
                .collect::<Vec<_>>(),
            [("002.sql", 5, "varchr")]
        );
    }

    #[test]
    fn string_literals_and_nested_comments_neither_declare_nor_hide_declarations() {
        // A literal's comment marker ends with it; a commented-out declaration, nested comments included, declares nothing.
        let sql = "CREATE TABLE notes (a text DEFAULT '/*', b text DEFAULT '--', c text DEFAULT E'it\\'s /*');\n\
                   CREATE DOMAIN email AS text;\n\
                   /* outer /* inner */ CREATE DOMAIN varchr AS text; */\n\
                   INSERT INTO logs VALUES ('CREATE EXTENSION imaginary');\n\
                   DO $$ BEGIN EXECUTE 'CREATE TYPE dynamic AS ENUM (''a'')'; END $$;\n\
                   CREATE TABLE people (e email, f varchr(20), g dynamic);";
        assert_eq!(unknown_in(sql, Dialect::Postgres), [("people.f".to_owned(), "varchr".to_owned())]);
    }

    #[test]
    fn a_table_left_out_is_still_a_row_type() {
        let sql = "CREATE UNLOGGED TABLE cache_row (id int); CREATE TABLE events (id bigint, snapshot cache_row);";
        let rules = Rules::default().excluding(|table| table == "cache_row");
        let schema = read(&[("schema.sql".to_owned(), sql.to_owned())], Dialect::Postgres, &rules);
        assert!(schema.table("cache_row").is_none());
        assert_eq!(unknown(&schema, Dialect::Postgres, &declarations([sql])), Vec::new());
    }

    #[test]
    fn postgis_types_are_known() {
        let sql = "CREATE EXTENSION postgis; CREATE TABLE t (a geometry_dump, b geography, c valid_detail);";
        assert_eq!(unknown_in(sql, Dialect::Postgres), Vec::<(String, String)>::new());
    }

    #[test]
    fn an_apostrophe_in_a_dollar_quoted_body_hides_nothing_after_it() {
        let sql = "CREATE FUNCTION f() RETURNS void AS $fn$ BEGIN RAISE NOTICE 'ok'; -- don't\n END $fn$ LANGUAGE plpgsql;\n\
                   CREATE FUNCTION g() RETURNS text AS $$ SELECT 'it''s' $$ LANGUAGE sql;\n\
                   COMMENT ON FUNCTION g IS $c$don't$c$;\n\
                   CREATE DOMAIN email AS text; CREATE TABLE people (e email, f varchr(20));";
        assert_eq!(unknown_in(sql, Dialect::Postgres), [("people.f".to_owned(), "varchr".to_owned())]);
    }

    #[test]
    fn a_range_type_brings_its_multirange_type() {
        let sql = "CREATE TYPE floatrange AS RANGE (subtype = float8);\n\
                   CREATE TYPE public.ts_span AS RANGE (subtype = timestamptz);\n\
                   CREATE TYPE money_band AS RANGE (subtype = numeric, multirange_type_name = money_bands);\n\
                   CREATE TABLE t (a floatmultirange, b ts_span_multirange, c money_bands, d floatrange);";
        assert_eq!(unknown_in(sql, Dialect::Postgres), Vec::<(String, String)>::new());
    }

    #[test]
    fn deeply_nested_or_unclosed_quoting_reads_in_bounded_time() {
        let deep = format!("{}CREATE DOMAIN email AS text;{}", "$a$'".repeat(10_000), "'$a$".repeat(10_000));
        assert!(declarations([deep.as_str()]).types.len() <= 1);
        let dollars = "$".repeat(200_000);
        assert_eq!(declarations([dollars.as_str()]), Declarations::default());
    }

    #[test]
    fn a_renamed_type_domain_or_table_is_declared_by_its_new_name() {
        let sql = "CREATE TYPE addr AS (street text); ALTER TYPE addr RENAME TO address;\n\
                   CREATE DOMAIN e AS text; ALTER DOMAIN public.e RENAME TO email;\n\
                   CREATE TABLE old_rows (id int); ALTER TABLE IF EXISTS old_rows RENAME TO new_rows;\n\
                   CREATE TABLE t (a address, b email, c new_rows, d adress);";
        assert_eq!(unknown_in(sql, Dialect::Postgres), [("t.d".to_owned(), "adress".to_owned())]);
    }

    #[test]
    fn multirange_names_follow_postgresql() {
        let long = "abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyzabcdef";
        let sql = format!(
            "CREATE TYPE range_range AS RANGE (subtype = int4);\n\
             CREATE TYPE {long} AS RANGE (subtype = int4);\n\
             CREATE TABLE t (a multirange_range, b {}_multirange);",
            &long[..52]
        );
        assert_eq!(unknown_in(&sql, Dialect::Postgres), Vec::<(String, String)>::new());
    }

    #[test]
    fn vendor_and_extension_types_are_known() {
        let sql = "CREATE EXTENSION hstore; CREATE EXTENSION postgis_raster;\n\
                   CREATE TABLE t (a ghstore, b agg_count, c agg_samealignment, d super, e hllsketch, f varbyte(8));";
        assert_eq!(unknown_in(sql, Dialect::Postgres), Vec::<(String, String)>::new());
        assert_eq!(
            unknown_in("CREATE TABLE t (id int, a xmltype);", Dialect::Mysql),
            Vec::<(String, String)>::new()
        );
    }
}
