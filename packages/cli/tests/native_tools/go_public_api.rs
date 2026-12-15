//! go-public-api's output, pinned: the extraction (or failure) it writes for each fixture and input, byte for byte, so
//! a change to how it is built can prove its output unchanged.

use std::{fs, path::Path};

use serde_json::{Value, json};

use crate::common::{Scratch, collect, copy, definition, fixtures, selected, tool};

/// Compares `actual` with the file at `path`, byte for byte, or writes it there with `PROJECTIONS_UPDATE_GOLDEN=1`.
fn golden(path: &Path, actual: &str) {
    if std::env::var("PROJECTIONS_UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::write(path, actual).unwrap();
        return;
    }
    let expected =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}; set PROJECTIONS_UPDATE_GOLDEN=1 to write it", path.display()));
    assert!(
        expected == actual,
        "{} differs from the output; set PROJECTIONS_UPDATE_GOLDEN=1 to accept:\n{actual}",
        path.display()
    );
}

/// The output of collecting `root` with `inputs`, trusted or not, and its file's extension: the extraction (`json`), or
/// the failure's message with the scratch directory written `<scratch>` (`txt`).
fn output(scratch: &Path, root: &Path, inputs: Value, trusted: bool) -> (&'static str, String) {
    let mut inputs = inputs;
    inputs["goPath"] = json!(tool("PROJECTIONS_GO", "go"));
    let d = definition(
        "go-public-api",
        inputs,
        json!({"timeoutMs":300000,"environment":["HOME","GOCACHE","GOMODCACHE"],"network":false}),
    );
    match collect(root, &d, trusted) {
        Ok(extraction) => ("json", format!("{}\n", serde_json::to_string_pretty(&extraction).unwrap())),
        Err(error) => (
            "txt",
            format!("{error:#}\n").replace(&scratch.to_string_lossy().into_owned(), "<scratch>"),
        ),
    }
}

#[test]
fn native_go_public_api_output_is_pinned() {
    if !selected(&["PROJECTIONS_NATIVE_ECOSYSTEMS", "PROJECTIONS_NATIVE_GO"]) {
        return;
    }
    let goldens = Path::new(env!("CARGO_MANIFEST_DIR")).join("../extractors/go-public-api/tests/fixtures/goldens");
    fs::create_dir_all(&goldens).unwrap();
    let fixtures = fixtures("go-public-api");
    let scratch = Scratch::new();
    let check = |name: &str, root: &Path, inputs: Value, trusted: bool| {
        let (extension, text) = output(&scratch.0, root, inputs, trusted);
        golden(&goldens.join(format!("{name}.{extension}")), &text);
    };

    // Each fixture module at the root.
    for (name, fixture) in [
        ("compatibility-before", "compatibility/before"),
        ("compatibility-after", "compatibility/after"),
        ("test-only", "test-only"),
        ("respelled-before", "respelled/before"),
        ("respelled-after", "respelled/after"),
    ] {
        let root = scratch.0.join(name);
        copy(&fixtures.join(fixture), &root, &[]);
        check(name, &root, json!({}), true);
    }
    let root = scratch.0.join("compatibility-before");
    // Narrower patterns: a package, an internal one only, an import path beside a directory the module lacks.
    check("pattern-package", &root, json!({"patterns": ["."]}), true);
    check("pattern-internal", &root, json!({"patterns": ["./internal/..."]}), true);
    check(
        "pattern-import-path",
        &root,
        json!({"patterns": ["example.com/ledger", "./missing"]}),
        true,
    );
    check("pattern-absent", &root, json!({"patterns": ["./missing/..."]}), true);
    check("untrusted", &root, json!({}), false);

    // A module below the root, and the root without one.
    let nested = scratch.0.join("nested");
    copy(&fixtures.join("compatibility/after"), &nested.join("samples/ledger"), &[]);
    check("module", &nested, json!({"module": "samples/ledger"}), true);
    check(
        "module-patterns",
        &nested,
        json!({"module": "samples/ledger", "patterns": ["./internal/...", "."]}),
        true,
    );
    check(
        "module-pattern-absent",
        &nested,
        json!({"module": "samples/ledger", "patterns": ["./api/..."]}),
        true,
    );
    check("module-missing", &nested, json!({"module": "services/ledger"}), true);
    check("root-missing", &nested, json!({}), true);
    check("module-outside", &nested, json!({"module": "../other"}), true);

    // A workspace's go.work at the root, and a module of only `package main`.
    let workspace = scratch.0.join("workspace");
    copy(&fixtures.join("compatibility/before"), &workspace.join("ledger"), &[]);
    fs::write(workspace.join("go.work"), "go 1.24\n\nuse ./ledger\n").unwrap();
    check("workspace", &workspace, json!({"patterns": ["example.com/ledger/..."]}), true);
    let service = scratch.0.join("service");
    fs::create_dir_all(&service).unwrap();
    fs::write(service.join("go.mod"), "module example.com/service\n\ngo 1.24\n").unwrap();
    fs::write(
        service.join("main.go"),
        "package main\n\nfunc Serve() {}\n\nfunc main() { Serve() }\n",
    )
    .unwrap();
    check("main-only", &service, json!({}), true);

    // A package that doesn't type-check fails the extraction.
    let broken = scratch.0.join("broken");
    fs::create_dir_all(&broken).unwrap();
    fs::write(broken.join("go.mod"), "module example.com/broken\n\ngo 1.24\n").unwrap();
    fs::write(broken.join("broken.go"), "package broken\n\nvar Count int = \"many\"\n").unwrap();
    check("type-error", &broken, json!({}), true);
    check("invalid-patterns", &broken, json!({"patterns": ["-mod=vendor"]}), true);
}
