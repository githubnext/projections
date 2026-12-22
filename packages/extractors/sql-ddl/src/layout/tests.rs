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
    let ordered = Layout::Flyway.order(&found).unwrap();
    assert_eq!(
        paths(&ordered),
        ["V1.1__one_one.sql", "V2__two.sql", "V10__ten.sql", "R__views.sql"]
    );
    assert_eq!(ordered.ignored.len(), 2);
    let based = files(&[("V1__a.sql", ""), ("B2__base.sql", ""), ("V2__b.sql", ""), ("V3__c.sql", "")]);
    assert_eq!(paths(&Layout::Flyway.order(&based).unwrap()), ["B2__base.sql", "V3__c.sql"]);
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
    let ordered = Layout::Dbmate.order(&dbmate).unwrap();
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
    let ordered = Layout::Goose.order(&goose).unwrap();
    assert_eq!(ordered.migrations[0].sql, "\nCREATE TABLE a (id int);\n\n\n");
    assert_eq!(ordered.ignored[0].0, "00002_b.go");
}

#[test]
fn detects_golang_migrate_atlas_liquibase_and_numbered_files() {
    let migrate = files(&[("10_b.up.sql", ""), ("9_a.up.sql", ""), ("9_a.down.sql", "")]);
    assert_eq!(Layout::detect(&migrate), Layout::GolangMigrate);
    assert_eq!(
        paths(&Layout::GolangMigrate.order(&migrate).unwrap()),
        ["9_a.up.sql", "10_b.up.sql"]
    );
    assert_eq!(Layout::detect(&files(&[("atlas.sum", ""), ("20240101_a.sql", "")])), Layout::Atlas);
    let liquibase = files(&[("b.sql", "-- liquibase formatted sql\n"), ("a.sql", "--liquibase formatted sql\n")]);
    assert_eq!(Layout::detect(&liquibase), Layout::Liquibase);
    assert_eq!(paths(&Layout::Liquibase.order(&liquibase).unwrap()), ["a.sql", "b.sql"]);
    let dbup = files(&[("Script0010 - Index.sql", ""), ("Script0002 - Tables.sql", "")]);
    assert_eq!(Layout::detect(&dbup), Layout::DbUp);
    assert_eq!(
        paths(&Layout::DbUp.order(&dbup).unwrap()),
        ["Script0002 - Tables.sql", "Script0010 - Index.sql"]
    );
    let plain = files(&[("init.sql", ""), ("010_c.sql", ""), ("2_b.sql", "")]);
    assert_eq!(Layout::detect(&plain), Layout::Numbered);
    assert_eq!(
        paths(&Layout::Numbered.order(&plain).unwrap()),
        ["2_b.sql", "010_c.sql", "init.sql"]
    );
}

#[test]
fn reylo_runs_its_lock_s_order_then_what_it_doesn_t_list_yet() {
    // The lock beside the directory: a migration merged second runs second, whatever its timestamp.
    let lock = "# On a conflict, keep main's and run reylo migrate dev\nversion: 1\nschema: 0a1b2c3d\nmigrations:\n  - name: init.sql\n    checksum: 1a2b3c4d\n  - name: 20240312150000_b.sql\n    checksum: 2b3c4d5e\n  - name: 20240310120000_a.sql\n    checksum: 3c4d5e6f\n";
    let mut found = files(&[
        ("reylo/reylo.lock", lock),
        ("reylo/migrations/20240310120000_a.sql", ""),
        ("reylo/migrations/20240320000000_draft.sql", ""),
        ("reylo/migrations/20240312150000_b.sql", ""),
        ("reylo/migrations/init.sql", ""),
    ]);
    assert_eq!(Layout::detect(&found), Layout::Reylo);
    // The lock names the layout only when every SQL file is named as a Reylo migration, as Reylo refuses any other;
    // its contents aren't read.
    let flyway = files(&[("reylo.lock", ""), ("migrations/V1__a.sql", "")]);
    assert_eq!(Layout::detect(&flyway), Layout::Flyway);
    found.push(("reylo/migrations/notes.sql".into(), String::new()));
    assert_eq!(Layout::detect(&found), Layout::Numbered);
    let ordered = Layout::Reylo.order(&found).unwrap();
    assert_eq!(
        paths(&ordered),
        [
            "init.sql",
            "20240312150000_b.sql",
            "20240310120000_a.sql",
            "20240320000000_draft.sql"
        ]
    );
    assert_eq!(ordered.migrations[0].version, None);
    assert_eq!(ordered.migrations[1].version.as_deref(), Some("20240312150000"));
    assert_eq!(
        ordered.ignored,
        [(
            "reylo/migrations/notes.sql".to_owned(),
            "not named as a Reylo migration (init.sql or <yyyymmddhhmmss>_<name>.sql)".to_owned()
        )]
    );
    // Without a lock, init.sql first and the others by name; a lock as written up to Reylo 0.8.2, and one listing a
    // migration the directory doesn't have.
    let unlocked = files(&[("m/20240102000000_b.sql", ""), ("m/init.sql", ""), ("m/20240101000000_a.sql", "")]);
    assert_eq!(
        paths(&Layout::Reylo.order(&unlocked).unwrap()),
        ["init.sql", "20240101000000_a.sql", "20240102000000_b.sql"]
    );
    let old = files(&[
        (
            "reylo.lock",
            "migrations:\n  - init.sql 1a2b3c4d\n  - 20240101000000_gone.sql 2b3c4d5e\n",
        ),
        ("m/init.sql", ""),
    ]);
    let ordered = Layout::Reylo.order(&old).unwrap();
    assert_eq!(paths(&ordered), ["init.sql"]);
    assert_eq!(
        ordered.ignored,
        [(
            "reylo.lock".to_owned(),
            "entry 2 of its migrations names a file the directory doesn't have".to_owned()
        )]
    );
}

#[test]
fn a_reylo_lock_it_can_t_read_fails() {
    for (lock, error) in [
        ("version: 3\nmigrations: []\n", "a lock of a version Projections doesn't read"),
        ("migrations: init.sql\n", "migrations aren't a list"),
        (
            "migrations:\n  - checksum: 1a2b3c4d\n",
            "reylo/reylo.lock: entry 1 of its migrations has no name",
        ),
        ("migrations: [\n", "Invalid YAML"),
    ] {
        let found = files(&[("reylo/reylo.lock", lock), ("reylo/migrations/init.sql", "")]);
        let failure = Layout::Reylo.order(&found).unwrap_err();
        assert!(format!("{failure:#}").contains(error), "{lock}: {failure:#}");
    }
}
