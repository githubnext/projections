//! The SQL dialects the reader parses: PostgreSQL, MySQL (and MariaDB) and SQLite, named, configured or detected from
//! what only one of them writes.

use crate::text::code;
use sqlparser::dialect::{MySqlDialect, PostgreSqlDialect, SQLiteDialect};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Dialect {
    Postgres,
    Mysql,
    Sqlite,
}

/// What each dialect writes and the others don't, outside comments and strings, upper-cased: a backtick-quoted name
/// is MySQL's, `::` casts PostgreSQL's, `AUTOINCREMENT` (one word) SQLite's.
const SIGNALS: [(Dialect, &[&str]); 3] = [
    (
        Dialect::Postgres,
        &[
            "PG_CATALOG",
            "::",
            "BIGSERIAL",
            "SMALLSERIAL",
            " SERIAL",
            "JSONB",
            "TIMESTAMPTZ",
            "CREATE EXTENSION",
            "AS ENUM",
            "AS IDENTITY",
            "USING GIN",
            "USING GIST",
            "CONCURRENTLY",
            "DOUBLE PRECISION",
            "BYTEA",
        ],
    ),
    (
        Dialect::Mysql,
        &[
            "`",
            "ENGINE=",
            "ENGINE =",
            "AUTO_INCREMENT",
            " UNSIGNED",
            "CHARSET",
            "TINYINT",
            "MEDIUMTEXT",
            "LONGTEXT",
        ],
    ),
    (
        Dialect::Sqlite,
        &["AUTOINCREMENT", "WITHOUT ROWID", "PRAGMA", "SQLITE_", ") STRICT"],
    ),
];

/// The dialect a set of files was read in, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detection {
    pub dialect: Dialect,
    /// The signals of the chosen dialect that the files hold: `AUTO_INCREMENT`, `::`.
    pub signals: Vec<&'static str>,
    /// Why the choice is an assumption, when it is: no dialect's signals, or more than one dialect's.
    pub assumed: Option<String>,
}

impl Dialect {
    /// Every dialect, in the order a tie between their signals is broken.
    pub const ALL: [Dialect; 3] = [Dialect::Postgres, Dialect::Mysql, Dialect::Sqlite];

    /// The name an extraction writes and `inputs.dialect` takes: `postgresql`, `mysql` or `sqlite`.
    pub fn name(self) -> &'static str {
        match self {
            Dialect::Postgres => "postgresql",
            Dialect::Mysql => "mysql",
            Dialect::Sqlite => "sqlite",
        }
    }

    /// The dialect a name means, with the common aliases: `postgres`, `pg`, `mariadb`, `sqlite3`.
    pub fn named(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "postgresql" | "postgres" | "pg" => Some(Dialect::Postgres),
            "mysql" | "mariadb" => Some(Dialect::Mysql),
            "sqlite" | "sqlite3" => Some(Dialect::Sqlite),
            _ => None,
        }
    }

    /// sqlparser's dialect, to tokenize and parse it.
    pub fn parser(self) -> Box<dyn sqlparser::dialect::Dialect> {
        match self {
            Dialect::Postgres => Box::new(PostgreSqlDialect {}),
            Dialect::Mysql => Box::new(MySqlDialect {}),
            Dialect::Sqlite => Box::new(SQLiteDialect {}),
        }
    }

    /// The database a schema dump is from, by what only its own dump tool writes: pg_dump's `pg_catalog`, mysqldump's
    /// backticks and `ENGINE=`, PostgreSQL's `::` casts, SQLite's `AUTOINCREMENT`, `sqlite_` tables and quoted
    /// `IF NOT EXISTS` names; PostgreSQL otherwise. `db/structure.sql` and other dumps are read in it.
    pub fn of_dump(source: &str) -> Self {
        // Outside comments and strings, where a backtick or `::` is only text.
        let code = code(source);
        if code.contains("pg_catalog") {
            Dialect::Postgres
        } else if code.contains('`') || code.contains("ENGINE=") {
            Dialect::Mysql
        } else if code.contains("::") {
            Dialect::Postgres
        } else if code.contains("AUTOINCREMENT") || code.contains("sqlite_") || code.contains("IF NOT EXISTS \"") {
            Dialect::Sqlite
        } else {
            Dialect::Postgres
        }
    }

    /// The dialect hand-written files (a schema, migrations) are in: the one whose [`SIGNALS`] they hold the most of.
    /// With none, or a tie, it is PostgreSQL, or the first tied, and [`Detection::assumed`] says why.
    pub fn detect<'a>(sources: impl IntoIterator<Item = &'a str>) -> Detection {
        let mut code = String::new();
        for source in sources {
            code.push_str(&self::code(source).to_ascii_uppercase());
            code.push('\n');
        }
        let found: Vec<(Dialect, Vec<&'static str>)> = SIGNALS
            .iter()
            .map(|(dialect, signals)| (*dialect, signals.iter().copied().filter(|s| code.contains(s)).collect()))
            .collect();
        let most = found.iter().map(|(_, signals)| signals.len()).max().unwrap_or_default();
        let leading: Vec<&(Dialect, Vec<&str>)> = found.iter().filter(|(_, s)| s.len() == most).collect();
        let others: Vec<String> = found
            .iter()
            .filter(|(_, signals)| !signals.is_empty())
            .map(|(dialect, signals)| {
                format!(
                    "{} ({})",
                    dialect.name(),
                    signals.iter().map(|s| s.trim()).collect::<Vec<_>>().join(", ")
                )
            })
            .collect();
        match leading.as_slice() {
            _ if most == 0 => Detection {
                dialect: Dialect::Postgres,
                signals: vec![],
                assumed: Some("nothing in the files is only PostgreSQL's, MySQL's or SQLite's, so they are read as PostgreSQL".into()),
            },
            [(dialect, signals)] => Detection {
                dialect: *dialect,
                signals: signals.clone(),
                assumed: (others.len() > 1).then(|| {
                    format!(
                        "the files hold more than one dialect's syntax ({}); they are read as {}, which they hold the most of",
                        others.join("; "),
                        dialect.name()
                    )
                }),
            },
            [(dialect, signals), ..] => Detection {
                dialect: *dialect,
                signals: signals.clone(),
                assumed: Some(format!(
                    "the files hold as much of more than one dialect's syntax ({}); they are read as {}",
                    others.join("; "),
                    dialect.name()
                )),
            },
            [] => unreachable!("one dialect has the most signals"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_the_dialect_whose_syntax_the_files_hold() {
        let mysql = Dialect::detect(["CREATE TABLE `users` (id int unsigned NOT NULL AUTO_INCREMENT)"]);
        assert_eq!((mysql.dialect, mysql.assumed), (Dialect::Mysql, None));
        let sqlite = Dialect::detect(["CREATE TABLE users (id INTEGER PRIMARY KEY AUTOINCREMENT) STRICT;"]);
        assert_eq!(sqlite.dialect, Dialect::Sqlite);
        let postgres = Dialect::detect(["CREATE TABLE users (id bigserial PRIMARY KEY, data jsonb)"]);
        assert_eq!(postgres.dialect, Dialect::Postgres);
        // `--` comments and strings aren't syntax.
        let plain = Dialect::detect(["-- `quoted`\nCREATE TABLE users (id integer PRIMARY KEY, note text DEFAULT 'a::b')"]);
        assert_eq!(plain.dialect, Dialect::Postgres);
        assert!(plain.assumed.unwrap().contains("read as PostgreSQL"));
        let mixed = Dialect::detect(["CREATE TABLE `a` (id int);", "CREATE TABLE b (id serial, c jsonb);"]);
        assert_eq!(mixed.dialect, Dialect::Postgres);
        assert!(mixed.assumed.unwrap().contains("mysql (`)"));
    }

    #[test]
    fn names_its_dialects_and_their_aliases() {
        for dialect in Dialect::ALL {
            assert_eq!(Dialect::named(dialect.name()), Some(dialect));
        }
        assert_eq!(Dialect::named("MariaDB"), Some(Dialect::Mysql));
        assert_eq!(Dialect::named("oracle"), None);
    }
}
