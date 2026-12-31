use super::*;
use projections_extractor_sdk::testing;

fn fixtures() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

#[test]
fn it_reads_files_alone_with_the_machine_s_node() {
    let described = descriptor();
    assert!(matches!(described.access, projections_extractor_sdk::Access::Files));
    assert!(matches!(described.trust, Trust::None));
    assert!(!requires_trust(&json!({})));
    assert_eq!(programs(&json!({}))[0].program, "node");
}

// The same cases as the library's `locate.test.ts` reads, so what explore finds here and what the library reads agree.
#[test]
fn configs_and_migration_folders_are_found_as_the_library_finds_them() {
    let cases: Value = serde_json::from_str(&std::fs::read_to_string(fixtures().join("discovery.json")).unwrap()).unwrap();
    let mut files: Vec<String> = serde_json::from_value(cases["files"].clone()).unwrap();
    files.sort();
    let mut migrations: Vec<&str> = files.iter().filter_map(|file| migration_root(file, &files)).collect();
    migrations.sort_unstable();
    migrations.dedup();
    assert_eq!(json!(migrations), cases["migrations"]);
    let configs: Vec<&String> = files.iter().filter(|file| is_config(file)).collect();
    assert_eq!(json!(configs), cases["configs"]);
}

fn context(root: &Path, inputs: Value) -> Context {
    let files = projections_extractor_sdk::repository_files(root).unwrap();
    testing::context(root, json!({"id": "database", "extractor": ID, "inputs": inputs})).with_files(files)
}

#[test]
fn a_revision_without_migrations_is_absent_as_the_library_writes_it() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("README.md"), "No database yet\n").unwrap();
    // A snapshot that isn't beside a migration.sql, a test's say, is no migration, as the library reads it.
    std::fs::create_dir_all(root.path().join("tests/__snapshots__")).unwrap();
    std::fs::write(root.path().join("tests/__snapshots__/snapshot.json"), "{}\n").unwrap();
    let extraction = testing::extract(&context(root.path(), json!({})), |cx| Ok(without_migrations(cx)?.unwrap())).unwrap();
    let golden: Value = serde_json::from_str(&std::fs::read_to_string(fixtures().join("expected/empty.json")).unwrap()).unwrap();
    assert_eq!(extraction, golden);

    // An input that names nothing the revision has is absent the same way, naming it.
    for (inputs, missing) in [
        (json!({"out": "db/migrations"}), "db/migrations"),
        (json!({"config": "db/drizzle.config.ts"}), "db/drizzle.config.ts"),
        (json!({"out": "db/migrations", "config": "drizzle.config.ts"}), "db/migrations"),
        // Read lexically, as the library reads it.
        (json!({"out": "./db/migrations/"}), "db/migrations"),
        (json!({"out": "apps/../db/migrations"}), "db/migrations"),
        (json!({"config": "./db/drizzle.config.ts"}), "db/drizzle.config.ts"),
    ] {
        let extraction = testing::extract(&context(root.path(), inputs), |cx| Ok(without_migrations(cx)?.unwrap())).unwrap();
        let mut expected = golden.clone();
        expected["missingInputs"] = json!([missing]);
        assert_eq!(extraction, expected, "{missing}");
    }

    // A revision with something to read, or an input the library refuses, is the library's to read.
    std::fs::write(root.path().join("drizzle.config.ts"), "export default {}\n").unwrap();
    for inputs in [
        json!({}),
        json!({"config": "drizzle.config.ts"}),
        json!({"out": "../elsewhere"}),
        json!({"out": "apps/../../elsewhere"}),
        json!({"out": "./"}),
        json!({"out": 2}),
        // Definitions the library refuses, whatever the revision holds: it reports them.
        json!({"out": "db/migrations", "extra": true}),
        json!({"out": "db/migrations", "config": 42}),
        json!({"out": ""}),
        json!({"owner": "Library"}),
    ] {
        assert!(
            without_migrations(&context(root.path(), inputs.clone())).unwrap().is_none(),
            "{inputs}"
        );
    }
}

#[test]
fn an_input_whose_existence_the_scope_cant_tell_is_the_library_s_to_read() {
    // The declared scope lists the history's files, not the folder that holds them.
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("drizzle/meta")).unwrap();
    std::fs::write(root.path().join("drizzle/meta/_journal.json"), "{\"entries\":[]}\n").unwrap();
    let request = json!({
        "protocolVersion": 0,
        "projection": {"id": "database", "definition": {"id": "database", "extractor": ID, "inputs": {"out": "drizzle"}}},
        "repository": {
            "mode": "materialized",
            "root": root.path(),
            "scope": ["drizzle/meta/_journal.json"],
            "declaredScope": ["drizzle/meta/_journal.json"],
            "revision": {"kind": "commit", "ref": "HEAD", "commit": "c", "dirty": false},
        },
        "capabilities": {"trusted": false, "network": false},
    });
    let cx = Context::new(ID, request).unwrap();
    assert!(without_migrations(&cx).unwrap().is_none());
}
