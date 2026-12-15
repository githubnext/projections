//! swift-public-api's output, pinned: the extraction (or failure) and the diagnostics it writes for each fixture and
//! input, byte for byte, so a change to how it is built can prove its output unchanged.

use projections_extractor_sdk::{repository_files, testing};
use projections_extractor_swift_public_api::collect;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to.join(entry.file_name()));
        } else {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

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

/// Pins what collecting `root` with `inputs` writes: the extraction as `<name>.json` (or the failure as `<name>.txt`),
/// and its diagnostics as `<name>.diagnostics.txt` when it has any.
fn check(name: &str, root: &Path, inputs: Value) {
    let goldens = fixtures().join("goldens");
    fs::create_dir_all(&goldens).unwrap();
    let root = root.canonicalize().unwrap();
    let files = repository_files(&root).unwrap();
    let definition = json!({"id": "api", "extractor": "swift-public-api", "inputs": inputs});
    let cx = testing::context(&root, definition).with_files(files);
    match testing::extract(&cx, collect) {
        Ok(extraction) => golden(
            &goldens.join(format!("{name}.json")),
            &format!("{}\n", serde_json::to_string_pretty(&extraction).unwrap()),
        ),
        Err(error) => golden(&goldens.join(format!("{name}.txt")), &format!("{error:#}\n")),
    }
    let diagnostics = cx.diagnostics();
    let file = goldens.join(format!("{name}.diagnostics.txt"));
    if !diagnostics.is_empty() || file.exists() {
        golden(&file, &diagnostics);
    }
}

#[test]
fn swift_public_api_output_is_pinned() {
    let scratch = tempfile::tempdir().unwrap();
    let compatibility = scratch.path().join("compatibility");
    copy(&fixtures().join("compatibility"), &compatibility);
    for side in ["before", "after"] {
        check(side, &compatibility, json!({"symbolGraphPath": format!("{side}.symbols")}));
        check(
            &format!("{side}-ledger"),
            &compatibility,
            json!({"symbolGraphPath": format!("{side}.symbols"), "modules": ["Ledger"]}),
        );
    }
    check(
        "after-unknown-module",
        &compatibility,
        json!({"symbolGraphPath": "after.symbols", "modules": ["Missing"]}),
    );
    check("graphs-missing", &compatibility, json!({"symbolGraphPath": "exported.symbols"}));
    check("graphs-none", &compatibility, json!({"symbolGraphPath": "after"}));
    check("untrusted", &compatibility.join("after"), json!({}));
    check("manifest-missing", &compatibility, json!({"packagePath": "Packages/Ledger"}));

    let constrained = scratch.path().join("constrained-extensions");
    copy(&fixtures().join("constrained-extensions"), &constrained);
    check("constrained", &constrained, json!({"symbolGraphPath": "package.symbols"}));
    check(
        "constrained-repro",
        &constrained,
        json!({"symbolGraphPath": "package.symbols", "modules": ["Repro"]}),
    );

    let broken = scratch.path().join("broken");
    write(&broken, "graphs/Broken.symbols.json", "{\"module\": ");
    check("not-json", &broken, json!({"symbolGraphPath": "graphs"}));
    write(
        &broken,
        "future/Future.symbols.json",
        "{\"metadata\": {\"formatVersion\": {\"major\": 1, \"minor\": 0, \"patch\": 0}}, \"module\": {\"name\": \"Future\"}, \"symbols\": [], \"relationships\": []}",
    );
    check("future-format", &broken, json!({"symbolGraphPath": "future"}));
}
