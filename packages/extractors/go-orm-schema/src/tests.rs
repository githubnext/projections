use super::*;
use projections_extractor_sdk::{Output, testing};
use std::fs;
use std::path::{Path, PathBuf};

fn scratch(files: &[(&str, &str)]) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../target/go-orm-schema-unit-tests")
        .join(format!(
            "{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
    fs::create_dir_all(&root).unwrap();
    for (path, text) in files {
        fs::write(root.join(path), text).unwrap();
    }
    projections_extractor_sdk::canonical(&root).unwrap()
}

fn context(root: &Path, inputs: Value) -> Context {
    let definition = json!({"id": "schema", "extractor": ID, "inputs": inputs});
    testing::trusted(root, definition).with_files(projections_extractor_sdk::repository_files(root).unwrap())
}

/// The built-in is the Go SDK's program: it gets the extractor request on stdin, as an extension would, and its
/// extraction is the built-in's, unchanged.
#[test]
fn the_program_gets_the_request_and_its_extraction_is_the_built_ins() {
    let root = scratch(&[("main.go", "package main\n")]);
    let extraction = json!({"protocolVersion": 0, "schema": "database/v0", "presence": "present",
        "entities": [{"id": "table:users", "kind": "table", "label": "users", "data": {"name": "users"}}], "relationships": [],
        "metadata": {"framework": "gorm"}});
    let returned = extraction.clone();
    let cx = context(&root, json!({"goHelperPath": "/opt/go-orm-schema", "inferForeignKeys": false})).with_tools(move |call| {
        assert_eq!(call.argv, ["/opt/go-orm-schema"]);
        let request: Value = serde_json::from_str(call.stdin.unwrap()).unwrap();
        assert_eq!(request["projection"]["definition"]["inputs"]["inferForeignKeys"], false);
        Ok(Output {
            stdout: returned.to_string(),
            stderr: String::new(),
        })
    });
    assert_eq!(collect(&cx).unwrap(), extraction);
    fs::remove_dir_all(&root).unwrap();
}

/// A revision without Go source, or without the paths the definition names, has no schema, and the program, which would
/// need Go, never runs, unless the inputs leave it to the program.
#[test]
fn a_revision_without_what_it_reads_is_absent_without_go() {
    let root = scratch(&[("README.md", "# Shop\n")]);
    // As the program writes it for a revision whose Go source registers no models.
    let program: Value = serde_json::from_str(
        &fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/goldens/absent.json")).unwrap(),
    )
    .unwrap();
    let cx = context(&root, json!({})).with_tools(|_| unreachable!("Go never runs"));
    let extraction = collect(&cx).and_then(|extraction| cx.finish(extraction)).unwrap();
    assert_eq!(extraction, program);
    let cx = context(&root, json!({"paths": ["server/models", "./cmd/"]})).with_tools(|_| unreachable!("Go never runs"));
    let extraction = collect(&cx).and_then(|extraction| cx.finish(extraction)).unwrap();
    assert_eq!(extraction["presence"], "absent");
    assert_eq!(extraction["missingInputs"], json!(["cmd", "server/models"]));
    assert_eq!(extraction["metadata"], program["metadata"]);
    // A path that's there, or other inputs: the program runs.
    for inputs in [
        json!({"paths": ["README.md"]}),
        json!({"paths": "README.md", "exclude": "vendor", "inferForeignKeys": false}),
    ] {
        let cx = context(&root, inputs.clone()).with_tools(|_| anyhow::bail!("Go ran"));
        assert!(format!("{:#}", collect(&cx).unwrap_err()).contains("Go ran"), "{inputs}");
    }
    fs::remove_dir_all(&root).unwrap();
}

/// Inputs the program rejects fail as it fails them (the goldens are its failures), without Go.
#[test]
fn invalid_inputs_fail_as_the_program_fails_them_without_go() {
    let root = scratch(&[("main.go", "package main\n")]);
    let golden = |name: &str| {
        fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/goldens")
                .join(format!("{name}.txt")),
        )
        .unwrap()
    };
    for (inputs, failure) in [
        (json!({"inferForeignKeys": "yes"}), golden("forge-v2-invalid-infer")),
        (json!({"paths": []}), golden("forge-v2-paths-none")),
        (
            json!({"paths": ["models", " "]}),
            "inputs.paths isn't a list of paths: name each directory or file, relative to the project. First: inputs.paths must be a nonempty string without NULs\n".to_owned(),
        ),
        (
            json!({"exclude": 7}),
            "inputs.exclude isn't a list of paths: name each directory or file, relative to the project. First: inputs.exclude must be an array\n".to_owned(),
        ),
        (
            json!({"paths": [""]}),
            "inputs.paths isn't a list of paths: name each directory or file, relative to the project. First: inputs.paths must be a nonempty string without NULs\n".to_owned(),
        ),
    ] {
        let cx = context(&root, inputs.clone()).with_tools(|_| unreachable!("Go never runs"));
        assert_eq!(format!("{:#}\n", collect(&cx).unwrap_err()), failure, "{inputs}");
    }
    fs::remove_dir_all(&root).unwrap();
}

/// The Rust side's limitations and authority are the Go SDK's.
#[test]
fn the_limitations_and_authority_are_the_go_sdks() {
    let go = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../sdk-go/goorm/extract.go")).unwrap();
    for text in LIMITATIONS.iter().chain([&AUTHORITY]) {
        assert!(go.contains(&format!("\"{text}\"")), "{text}");
    }
}

#[test]
fn conventions_are_checked_when_the_definition_loads() {
    assert!(check_inputs(&json!({"conventions": {"naming": {"tables": {"prefix": "shop_"}}}})).is_ok());
    let problems = check_inputs(&json!({"conventions": {"naming": {"columns": {"case": "snake"}}, "fields": {}}})).unwrap_err();
    let found: Vec<String> = problems.0.iter().map(|p| format!("{}: {}", p.pointer, p.message)).collect();
    assert!(
        found
            .iter()
            .any(|p| p.starts_with("/inputs/conventions/naming/columns: ") && p.contains("tables only")),
        "{found:?}"
    );
    assert!(found.iter().any(|p| p.starts_with("/inputs/conventions/fields: ")), "{found:?}");
    let problems = check_inputs(&json!({"conventions": {"naming": {"tables": {"name": "logical.size()"}}}})).unwrap_err();
    assert!(problems.0[0].message.contains("returns int"), "{problems}");
}

#[test]
fn relevance_hints_are_the_go_sources_it_reads() {
    assert_eq!(relevance(&json!({})), ["**/*.go"]);
    assert_eq!(relevance(&json!({"paths": ["server/models"]})), ["server/models"]);
}
