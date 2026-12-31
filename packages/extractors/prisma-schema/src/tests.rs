use super::*;
use projections_extractor_sdk::testing;
use std::path::Path;

#[test]
fn it_reads_the_project_with_the_machine_s_node_and_needs_no_trust() {
    let described = descriptor();
    assert!(matches!(described.access, projections_extractor_sdk::Access::Checkout));
    assert!(matches!(described.trust, Trust::None));
    assert!(!requires_trust(
        &json!({"conventions": {"fields": {"pii": {"on": ["column"], "tag": "pii"}}}})
    ));
    assert_eq!(programs(&json!({}))[0].program, "node");
    // A snapshot is read here, without Node.
    assert!(programs(&json!({"snapshot": "schema.json"})).is_empty());
}

#[test]
fn review_contract_files_are_relevant_with_and_without_schema_selection() {
    let default = relevance(&json!({}));
    assert!(default.contains(&"**/*.json".to_owned()));
    let selected = relevance(&json!({"schema": "prisma/custom.prisma"}));
    assert!(selected.contains(&"prisma/custom.prisma".to_owned()));
    assert!(selected.contains(&"prisma/custom.json".to_owned()));
    assert!(selected.contains(&"**/contract.json".to_owned()));
    let folder = relevance(&json!({"schemas": ["prisma"]}));
    assert!(folder.contains(&"prisma".to_owned()));
    assert!(folder.contains(&"**/contract.json".to_owned()));
    let paths = relevance(&json!({"schemas": ["schema.prisma", "apps/[api]/db.prisma"]}));
    assert!(paths.contains(&"schema.json".to_owned()));
    assert!(paths.contains(&"apps/[[]api[]]/db.json".to_owned()));
    assert_eq!(relevance(&json!({"snapshot": "snapshot.json"})), ["snapshot.json"]);
}

#[test]
fn only_a_schema_before_prisma_8_loads_the_installed_prisma() {
    let files: Vec<String> = ["prisma/app.prisma", "prisma/contract.json", "legacy/old.prisma", "db/custom.schema"]
        .map(str::to_owned)
        .into();
    let read = |paths: &[String]| -> Vec<Option<String>> {
        paths
            .iter()
            .map(|path| match path.as_str() {
                "prisma/app.prisma" => Some("// use prisma-8\nmodel User {}\n".to_owned()),
                "legacy/old.prisma" | "db/custom.schema" => Some("model User {\n  id Int @id\n}\n".to_owned()),
                _ => None,
            })
            .collect()
    };
    let loads = |inputs: Value| loads_installed_prisma(&inputs, &files, &read);
    // Prisma 8 schemas are read from their contract; a snapshot in Rust.
    assert!(!loads(json!({"schema": "prisma"})));
    assert!(!loads(json!({"schemas": ["./prisma/app.prisma"]})));
    assert!(!loads(json!({"snapshot": "schema.json"})));
    // A revision without the schema it selects reads none.
    assert!(!loads(json!({"schema": "missing.prisma"})));
    // An earlier schema, discovered, named or in a named folder, is read with the installed Prisma.
    assert!(loads(json!({})));
    assert!(loads(json!({"schemas": ["prisma", "legacy"]})));
    assert!(loads(json!({"schema": "db/custom.schema"})));
    // A path it can't follow as the package does may name one.
    assert!(loads(json!({"schema": "../shared/schema.prisma"})));
    assert!(loads(json!({"schema": "/repo/schema.prisma"})));
}

/// `tests/prisma-8-markers.txt`'s cases: whether each source is marked, and the source.
fn markers() -> Vec<(bool, String)> {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/prisma-8-markers.txt")).unwrap();
    text.lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let (kind, source) = line.split_once('\t').unwrap();
            (kind == "marked", serde_json::from_str(source).unwrap())
        })
        .collect()
}

#[test]
fn a_prisma_8_schema_is_marked_as_the_package_reads_it() {
    let cases = markers();
    assert!(cases.len() > 10);
    for (marked, source) in cases {
        assert_eq!(is_prisma_8(&source), marked, "{source:?}");
    }
}

fn context(root: &Path, inputs: Value) -> projections_extractor_sdk::Context {
    let files = projections_extractor_sdk::repository_files(root).unwrap();
    testing::context(root, json!({"id": "schema", "extractor": ID, "inputs": inputs})).with_files(files)
}

#[test]
fn a_revision_without_the_schema_it_selects_is_absent_as_the_package_writes_it_without_node() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("README.md"), "No schema yet\n").unwrap();
    let absent = |inputs: Value| testing::extract(&context(root.path(), inputs), |cx| Ok(without_schema(cx, None)?.unwrap())).unwrap();
    let extraction = absent(json!({}));
    assert_eq!(extraction["presence"], "absent");
    assert_eq!(extraction["missingInputs"], json!(["**/*.prisma"]));
    assert_eq!(extraction["entities"], json!([]));
    assert!(extraction.get("metadata").is_none());
    let selected = ["packages/api/prisma/schema.prisma".to_owned()];
    let cx = context(root.path(), json!({"schema": selected[0]}));
    let extraction = testing::extract(&cx, |cx| Ok(without_schema(cx, Some(&selected))?.unwrap())).unwrap();
    assert_eq!(extraction["presence"], "absent");
    assert_eq!(extraction["missingInputs"], json!(selected));
    // A revision with the schema is the package's to read.
    std::fs::write(root.path().join("schema.prisma"), "model A {\n  id Int @id\n}\n").unwrap();
    assert!(without_schema(&context(root.path(), json!({})), None).unwrap().is_none());
    let both = ["schema.prisma".to_owned(), "packages/api/prisma".to_owned()];
    let cx = context(root.path(), json!({"schemas": both}));
    assert!(without_schema(&cx, Some(&both)).unwrap().is_none());
}

#[test]
fn a_snapshot_is_read_without_node() {
    let root = tempfile::tempdir().unwrap();
    let snapshot = json!({"protocolVersion": 0, "schema": "database/v0", "entities": [
        {"id": "table:/A", "kind": "table", "label": "A", "data": {}},
        {"id": "column:table%3A%2FA/id", "kind": "column", "label": "id", "data": {"type": "Int"}}
    ], "relationships": []});
    std::fs::write(root.path().join("schema.json"), snapshot.to_string()).unwrap();
    let cx = context(root.path(), json!({"snapshot": "schema.json"}));
    let extraction = testing::extract(&cx, collect).unwrap();
    assert_eq!(extraction["entities"], snapshot["entities"]);
    assert_eq!(
        extraction["metadata"],
        json!({"authority": "pre-exported database schema", "snapshot": "schema.json"})
    );
    let cx = context(root.path(), json!({"snapshot": "exported/schema.json"}));
    let missing = testing::extract(&cx, collect).unwrap();
    assert_eq!(missing["presence"], "absent");
    assert_eq!(missing["missingInputs"], json!(["exported/schema.json"]));
}

#[test]
fn invalid_inputs_fail_before_node_runs() {
    let root = tempfile::tempdir().unwrap();
    let failure = |inputs: Value| format!("{:#}", testing::extract(&context(root.path(), inputs), collect).unwrap_err());
    assert!(failure(json!({"schemas": []})).contains("inputs.schemas names no schema"));
    assert!(failure(json!({"schemas": [1]})).contains("isn't a list of schema paths"));
    assert!(failure(json!({"snapshot": 1})).contains("inputs.snapshot isn't a file"));
    let conventions = failure(json!({"conventions": {"fields": {"type": {"on": ["column"], "tag": "type"}}}}));
    assert!(conventions.contains("type"), "{conventions}");
    assert!(check_inputs(&json!({"conventions": {"naming": {}}})).is_err());
    assert!(check_inputs(&json!({"conventions": {"fields": {"pii": {"on": ["column"], "tag": "pii"}}}})).is_ok());
}
