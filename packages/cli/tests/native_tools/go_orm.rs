//! Go ORM schema: the built-in, run by the CLI as it runs any extractor, with the project's own Go, gives the pinned
//! extraction of each fixture (the Go SDK's `goorm` tests pin them offline; this proves the program the CLI starts is
//! that library's, unchanged).

use std::fs;

use serde_json::{Value, json};

use crate::common::{Scratch, canonical, collect, copy, definition, fixtures, selected, tool};

fn enabled() -> bool {
    selected(&["PROJECTIONS_NATIVE_ECOSYSTEMS", "PROJECTIONS_NATIVE_GO"])
}

/// What the built-in gives for `root` and `inputs`, run with Go.
fn extract(root: &std::path::Path, inputs: Value) -> anyhow::Result<Value> {
    let mut inputs = inputs;
    inputs["goPath"] = json!(tool("PROJECTIONS_GO", "go"));
    let execution = json!({"timeoutMs": 300000, "environment": ["HOME", "GOCACHE", "GOMODCACHE"], "network": false});
    collect(root, &definition("go-orm-schema", inputs, execution), true)
}

/// The pinned extraction `name`.
fn golden(name: &str) -> Value {
    let text = fs::read_to_string(fixtures("go-orm-schema").join("goldens").join(format!("{name}.json"))).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn native_go_orm_schema_gives_the_pinned_extractions() {
    if !enabled() {
        return;
    }
    for (name, fixture, inputs) in [
        ("forge-v1", "forge/v1", json!({})),
        ("forge-v2", "forge/v2", json!({})),
        ("shop", "shop", json!({})),
        ("forge-v2-declared-keys", "forge/v2", json!({"inferForeignKeys": false})),
        ("forge-v2-models", "forge/v2", json!({"paths": ["models"]})),
    ] {
        let scratch = Scratch::new();
        copy(&fixtures("go-orm-schema").join(fixture), &scratch.0, &[]);
        let extraction = extract(&scratch.0, inputs).unwrap();
        assert_eq!(canonical(&extraction), canonical(&golden(name)), "{name}");
    }
}

#[test]
fn native_go_orm_schema_fails_and_is_absent_as_pinned() {
    if !enabled() {
        return;
    }
    let scratch = Scratch::new();
    copy(&fixtures("go-orm-schema").join("forge/v2"), &scratch.0, &[]);
    let failure = format!("{:#}", extract(&scratch.0, json!({"inferForeignKeys": "yes"})).unwrap_err());
    let pinned = fs::read_to_string(fixtures("go-orm-schema").join("goldens/forge-v2-invalid-infer.txt")).unwrap();
    assert!(failure.contains(pinned.trim_end()), "{failure}");

    let empty = Scratch::new();
    fs::write(empty.0.join("main.go"), "package main\n\nfunc main() {}\n").unwrap();
    assert_eq!(canonical(&extract(&empty.0, json!({})).unwrap()), canonical(&golden("absent")));
}
