//! Order: the migrations a tool would run from a directory, in the order it runs them, each the SQL it applies.
//!
//! A layout is a migration tool's file naming and the parts of a file it runs: Flyway's `V<version>__<name>.sql`
//! sorted by version, then its repeatable `R__<name>.sql`; golang-migrate's `<version>_<name>.up.sql`; dbmate's and
//! goose's `<version>_<name>.sql`, of which only the up section runs; Liquibase's formatted SQL changelogs; Atlas's
//! versioned files; DbUp's scripts, by name; and plain numbered files. The SQL a migration applies keeps its file's line numbers: the parts a
//! tool doesn't run are blank lines, so what's read from it points at the file.

use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Flyway: `V<version>__<name>.sql` by version, then `R__<name>.sql` by name; a `B<version>__` baseline starts
    /// the history, and `U<version>__` undo migrations don't run.
    Flyway,
    /// golang-migrate: `<version>_<name>.up.sql` by version; `.down.sql` files don't run.
    GolangMigrate,
    /// dbmate: `<version>_<name>.sql` by version, each its `-- migrate:up` section.
    Dbmate,
    /// goose: `<version>_<name>.sql` by version, each its `-- +goose Up` section.
    Goose,
    /// Liquibase formatted SQL: `--liquibase formatted sql` changelogs, by path, as `includeAll` runs them.
    Liquibase,
    /// Atlas: a directory with `atlas.sum`, its `<version>_<name>.sql` files by version.
    Atlas,
    /// DbUp: every script, by file name, as DbUp's default script sorter runs them (`Script0001 - Create tables.sql`).
    DbUp,
    /// Plain files, those with a leading number by it, then the others by name.
    Numbered,
}

/// One migration a layout runs: its file, its version, and the SQL it applies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Migration {
    pub path: String,
    pub version: Option<String>,
    /// The SQL that runs, with the file's other lines blank.
    pub sql: String,
}

/// A directory's migrations, in order, and the files in it that don't run, each with why.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Ordered {
    pub migrations: Vec<Migration>,
    pub ignored: Vec<(String, String)>,
}

impl Layout {
    pub const ALL: [Layout; 8] = [
        Layout::Flyway,
        Layout::GolangMigrate,
        Layout::Dbmate,
        Layout::Goose,
        Layout::Liquibase,
        Layout::Atlas,
        Layout::DbUp,
        Layout::Numbered,
    ];

    /// The name `inputs.layout` takes and an extraction writes.
    pub fn name(self) -> &'static str {
        match self {
            Layout::Flyway => "flyway",
            Layout::GolangMigrate => "golang-migrate",
            Layout::Dbmate => "dbmate",
            Layout::Goose => "goose",
            Layout::Liquibase => "liquibase",
            Layout::Atlas => "atlas",
            Layout::DbUp => "dbup",
            Layout::Numbered => "numbered",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Layout::ALL.into_iter().find(|layout| layout.name() == name.to_ascii_lowercase())
    }

    /// The layout of a directory's files (each its path and contents), by what only one tool writes: Atlas's
    /// `atlas.sum`, Flyway's `V1__` names, golang-migrate's `.up.sql`, dbmate's and goose's section markers and
    /// Liquibase's header; plain numbered files otherwise.
    pub fn detect(files: &[(String, String)]) -> Self {
        let named = |test: &dyn Fn(&str) -> bool| files.iter().any(|(path, _)| test(file_name(path)));
        let holds = |marker: &str| {
            files
                .iter()
                .filter(|(path, _)| path.ends_with(".sql"))
                .any(|(_, text)| text.lines().any(|line| line.trim().to_ascii_lowercase().starts_with(marker)))
        };
        let liquibase = files.iter().filter(|(path, _)| path.ends_with(".sql")).any(|(_, text)| {
            let first = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
            first.to_ascii_lowercase().replace(' ', "").starts_with("--liquibaseformattedsql")
        });
        if named(&|name| name == "atlas.sum") {
            Layout::Atlas
        } else if named(&|name| flyway(name).is_some()) {
            Layout::Flyway
        } else if named(&|name| name.ends_with(".up.sql")) {
            Layout::GolangMigrate
        } else if holds("-- migrate:up") {
            Layout::Dbmate
        } else if holds("-- +goose up") {
            Layout::Goose
        } else if liquibase {
            Layout::Liquibase
        } else if named(&dbup) {
            Layout::DbUp
        } else {
            Layout::Numbered
        }
    }

    /// The migrations of a directory's `files` (each its path and contents), in the order this layout runs them.
    pub fn order(self, files: &[(String, String)]) -> Ordered {
        let mut ordered = Ordered::default();
        let mut found: Vec<(Vec<String>, String, Migration)> = Vec::new();
        let mut baseline: Option<Vec<String>> = None;
        for (path, text) in files {
            let name = file_name(path);
            let ignore = |ordered: &mut Ordered, why: &str| ordered.ignored.push((path.clone(), why.to_owned()));
            if !name.ends_with(".sql") {
                if name.ends_with(".go") && self == Layout::Goose {
                    ignore(&mut ordered, "a Go migration, which Projections doesn't run");
                }
                continue;
            }
            let migration = |version: Option<&str>, sql: String| Migration {
                path: path.clone(),
                version: version.map(str::to_owned),
                sql,
            };
            match self {
                Layout::Flyway => match flyway(name) {
                    Some(('V', version, _)) => found.push((parts(version), String::new(), migration(Some(version), text.clone()))),
                    Some(('B', version, _)) => {
                        let version = parts(version);
                        if baseline.as_ref().is_none_or(|b| compare(&version, b) == Ordering::Greater) {
                            baseline = Some(version);
                        }
                        found.push((parts_of(name), "B".into(), migration(flyway(name).map(|f| f.1), text.clone())));
                    }
                    Some(('R', _, description)) => found.push((vec![], format!("R{description}"), migration(None, text.clone()))),
                    Some(_) => ignore(&mut ordered, "an undo migration, which doesn't run"),
                    None => ignore(&mut ordered, "not named as a Flyway migration (V<version>__<name>.sql)"),
                },
                Layout::GolangMigrate => match (name.strip_suffix(".up.sql"), leading_number(name)) {
                    (Some(_), Some(version)) => found.push((parts(version), name.into(), migration(Some(version), text.clone()))),
                    (None, _) if name.ends_with(".down.sql") => {}
                    _ => ignore(&mut ordered, "not named as a golang-migrate migration (<version>_<name>.up.sql)"),
                },
                Layout::Dbmate | Layout::Goose => {
                    let Some(version) = leading_number(name) else {
                        ignore(&mut ordered, "not named as a migration (<version>_<name>.sql)");
                        continue;
                    };
                    let (up, down) = match self {
                        Layout::Dbmate => ("-- migrate:up", "-- migrate:down"),
                        _ => ("-- +goose up", "-- +goose down"),
                    };
                    match section(text, up, down) {
                        Some(sql) => found.push((parts(version), name.into(), migration(Some(version), sql))),
                        None => ignore(&mut ordered, &format!("has no `{up}` section")),
                    }
                }
                Layout::Liquibase => found.push((vec![], path.clone(), migration(None, text.clone()))),
                Layout::Atlas => match leading_number(name) {
                    Some(version) => found.push((parts(version), name.into(), migration(Some(version), text.clone()))),
                    None => ignore(&mut ordered, "not named as an Atlas migration (<version>_<name>.sql)"),
                },
                Layout::DbUp => found.push((vec![], name.into(), migration(None, text.clone()))),
                Layout::Numbered => {
                    let version = leading_number(name);
                    found.push((
                        version.map(parts).unwrap_or_default(),
                        name.into(),
                        migration(version, text.clone()),
                    ));
                }
            }
        }
        if self == Layout::Flyway {
            // From the latest baseline: it, then the versions after it, then the repeatables.
            found.retain(|(version, kind, migration)| match (kind.as_str(), &baseline) {
                ("B", Some(latest)) => migration.version.as_deref().map(parts).as_ref() == Some(latest),
                ("", Some(latest)) => compare(version, latest) == Ordering::Greater,
                _ => true,
            });
            let rank = |kind: &str| match kind.chars().next() {
                Some('B') => 0,
                Some('R') => 2,
                _ => 1,
            };
            found.sort_by(|a, b| {
                rank(&a.1)
                    .cmp(&rank(&b.1))
                    .then_with(|| compare(&a.0, &b.0))
                    .then_with(|| a.1.cmp(&b.1))
            });
        } else {
            // Numbered files first, by number; the others by name.
            found.sort_by(|a, b| {
                (a.0.is_empty().cmp(&b.0.is_empty()))
                    .then_with(|| compare(&a.0, &b.0))
                    .then_with(|| a.1.cmp(&b.1))
            });
        }
        ordered.migrations = found.into_iter().map(|(_, _, migration)| migration).collect();
        ordered
    }
}

/// Whether a file is named as DbUp's scripts are: `Script` and a number.
fn dbup(name: &str) -> bool {
    name.get(..6).is_some_and(|prefix| prefix.eq_ignore_ascii_case("script")) && name[6..].starts_with(|c: char| c.is_ascii_digit())
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// A Flyway file name's prefix (`V`, `B`, `U` or `R`), version and description: `V1_2__add_users.sql` is
/// `('V', "1_2", "add_users")`.
fn flyway(name: &str) -> Option<(char, &str, &str)> {
    let stem = name.strip_suffix(".sql")?;
    let (head, description) = stem.split_once("__")?;
    let mut chars = head.chars();
    let prefix = chars.next()?.to_ascii_uppercase();
    let version = chars.as_str();
    match prefix {
        'R' if version.is_empty() => Some(('R', version, description)),
        'V' | 'B' | 'U' if !version.is_empty() && version.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '_') => {
            Some((prefix, version, description))
        }
        _ => None,
    }
}

/// A file name's leading number: `20240101120000` of `20240101120000_create_users.sql`.
fn leading_number(name: &str) -> Option<&str> {
    let end = name.find(|c: char| !c.is_ascii_digit()).unwrap_or(name.len());
    (end > 0).then(|| &name[..end])
}

/// A version's numeric parts: `1.10_2` is `1`, `10`, `2`.
fn parts(version: &str) -> Vec<String> {
    version
        .split(['.', '_'])
        .filter(|part| !part.is_empty())
        .map(|part| part.trim_start_matches('0').to_owned())
        .collect()
}

fn parts_of(name: &str) -> Vec<String> {
    flyway(name).map(|(_, version, _)| parts(version)).unwrap_or_default()
}

/// Compares versions part by part as numbers, of any length: `9` before `10`, `1.2` before `1.10`.
fn compare(a: &[String], b: &[String]) -> Ordering {
    for (x, y) in a.iter().zip(b) {
        let order = x.len().cmp(&y.len()).then_with(|| x.cmp(y));
        if order != Ordering::Equal {
            return order;
        }
    }
    a.len().cmp(&b.len())
}

/// The lines of `text` between a line that starts `up` and one that starts `down` (case-insensitive), with every
/// other line blank; `None` without an `up` line.
fn section(text: &str, up: &str, down: &str) -> Option<String> {
    let mut inside = false;
    let mut found = false;
    let mut kept = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let marker = line.trim().to_ascii_lowercase();
        if marker.starts_with(up) {
            (inside, found) = (true, true);
        } else if marker.starts_with(down) {
            inside = false;
        } else if inside {
            kept.push_str(line);
            continue;
        }
        if line.ends_with('\n') {
            kept.push('\n');
        }
    }
    found.then_some(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(names: &[(&str, &str)]) -> Vec<(String, String)> {
        names.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect()
    }

    fn paths(ordered: &Ordered) -> Vec<&str> {
        ordered.migrations.iter().map(|m| file_name(&m.path)).collect()
    }

    #[test]
    fn flyway_runs_versions_numerically_then_repeatables_from_the_latest_baseline() {
        let found = files(&[
            ("db/R__views.sql", ""),
            ("db/V10__ten.sql", ""),
            ("db/V2__two.sql", ""),
            ("db/V1.1__one_one.sql", ""),
            ("db/U2__undo.sql", ""),
            ("db/notes.sql", ""),
        ]);
        assert_eq!(Layout::detect(&found), Layout::Flyway);
        let ordered = Layout::Flyway.order(&found);
        assert_eq!(
            paths(&ordered),
            ["V1.1__one_one.sql", "V2__two.sql", "V10__ten.sql", "R__views.sql"]
        );
        assert_eq!(ordered.ignored.len(), 2);
        let based = files(&[("V1__a.sql", ""), ("B2__base.sql", ""), ("V2__b.sql", ""), ("V3__c.sql", "")]);
        assert_eq!(paths(&Layout::Flyway.order(&based)), ["B2__base.sql", "V3__c.sql"]);
    }

    #[test]
    fn dbmate_and_goose_run_only_the_up_section_keeping_its_lines() {
        let dbmate = files(&[
            (
                "2_b.sql",
                "-- migrate:up\nCREATE TABLE b (id int);\n-- migrate:down\nDROP TABLE b;\n",
            ),
            ("1_a.sql", "-- migrate:up\nCREATE TABLE a (id int);\n"),
        ]);
        assert_eq!(Layout::detect(&dbmate), Layout::Dbmate);
        let ordered = Layout::Dbmate.order(&dbmate);
        assert_eq!(paths(&ordered), ["1_a.sql", "2_b.sql"]);
        assert_eq!(ordered.migrations[1].sql, "\nCREATE TABLE b (id int);\n\n\n");
        let goose = files(&[
            (
                "00001_a.sql",
                "-- +goose Up\nCREATE TABLE a (id int);\n-- +goose Down\nDROP TABLE a;\n",
            ),
            ("00002_b.go", ""),
        ]);
        assert_eq!(Layout::detect(&goose), Layout::Goose);
        let ordered = Layout::Goose.order(&goose);
        assert_eq!(ordered.migrations[0].sql, "\nCREATE TABLE a (id int);\n\n\n");
        assert_eq!(ordered.ignored[0].0, "00002_b.go");
    }

    #[test]
    fn detects_golang_migrate_atlas_liquibase_and_numbered_files() {
        let migrate = files(&[("10_b.up.sql", ""), ("9_a.up.sql", ""), ("9_a.down.sql", "")]);
        assert_eq!(Layout::detect(&migrate), Layout::GolangMigrate);
        assert_eq!(paths(&Layout::GolangMigrate.order(&migrate)), ["9_a.up.sql", "10_b.up.sql"]);
        assert_eq!(Layout::detect(&files(&[("atlas.sum", ""), ("20240101_a.sql", "")])), Layout::Atlas);
        let liquibase = files(&[("b.sql", "-- liquibase formatted sql\n"), ("a.sql", "--liquibase formatted sql\n")]);
        assert_eq!(Layout::detect(&liquibase), Layout::Liquibase);
        assert_eq!(paths(&Layout::Liquibase.order(&liquibase)), ["a.sql", "b.sql"]);
        let dbup = files(&[("Script0010 - Index.sql", ""), ("Script0002 - Tables.sql", "")]);
        assert_eq!(Layout::detect(&dbup), Layout::DbUp);
        assert_eq!(
            paths(&Layout::DbUp.order(&dbup)),
            ["Script0002 - Tables.sql", "Script0010 - Index.sql"]
        );
        let plain = files(&[("init.sql", ""), ("010_c.sql", ""), ("2_b.sql", "")]);
        assert_eq!(Layout::detect(&plain), Layout::Numbered);
        assert_eq!(paths(&Layout::Numbered.order(&plain)), ["2_b.sql", "010_c.sql", "init.sql"]);
    }
}
