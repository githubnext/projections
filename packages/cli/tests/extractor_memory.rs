//! A built-in extractor's process past its memory ceiling is stopped, and its extraction fails saying so: here a
//! convention's hook that makes CEL build a string far past it before the hook's cost budget could charge it. Its own
//! test binary, since it sets the ceiling for the whole process.

mod support;

use projections_cli::extractors;
use serde_json::json;
use std::fs;

/// The ceiling: far above what prisma-schema holds for a small schema, far below what the hook asks for.
const CEILING: &str = "134217728";

#[test]
fn a_runaway_hook_fails_its_extraction_at_the_memory_ceiling_and_a_normal_one_is_unaffected() {
    // SAFETY: this test binary has this one test, so nothing reads the environment concurrently.
    unsafe { std::env::set_var("PROJECTIONS_EXTRACTOR_MEMORY_BYTES", CEILING) };
    let root = tempfile::tempdir().unwrap();
    let long = "x".repeat(100_000);
    fs::write(
        root.path().join("schema.prisma"),
        format!("datasource db {{\n  provider = \"sqlite\"\n  url = \"file:dev.db\"\n}}\n\n/// {long}\n/// @owner payments\nmodel Customer {{\n  id Int @id\n}}\n"),
    )
    .unwrap();
    let runner = crate::support::runner(root.path().into(), false).with_executable(env!("CARGO_BIN_EXE_projections"));
    let definition = |fields: serde_json::Value| json!({"id": "database", "extractor": "prisma-schema", "renderer": "database", "inputs": {"conventions": {"fields": fields}}});

    // Each `x` of the documentation becomes the whole documentation: 10 GB, which the cost budget charges only after.
    let runaway = definition(json!({"size": {"on": ["table"], "value": "model.docs[0].replace('x', model.docs[0]).size()"}}));
    let error = format!("{:#}", extractors::collect(root.path(), &runaway, &runner).unwrap_err());
    assert!(
        error.contains(
            "Extractor prisma-schema held more than 128 MiB of memory and was stopped (as PROJECTIONS_EXTRACTOR_MEMORY_BYTES sets)"
        ),
        "{error}"
    );

    // The same schema with an ordinary convention extracts under the same ceiling.
    let normal = definition(json!({"owner": {"on": ["table"], "tag": "owner"}}));
    let extraction = extractors::collect(root.path(), &normal, &runner).unwrap();
    let table = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entity| entity["kind"] == "table")
        .unwrap();
    assert_eq!(table["data"]["owner"], json!("payments"));
}
