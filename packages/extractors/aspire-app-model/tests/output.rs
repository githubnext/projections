//! aspire-app-model's output, pinned: the extraction (or failure) and the diagnostics it writes for each fixture and
//! input, byte for byte, so a change to how it is built can prove its output unchanged.

use projections_extractor_aspire_app_model::collect;
use projections_extractor_sdk::testing::{self, Process};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn listed(root: &Path, directory: &Path, files: &mut Vec<String>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            listed(root, &path, files);
        } else {
            files.push(path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
        }
    }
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

/// Pins what collecting the fixture revision `revision` with `inputs` writes: the extraction as `<name>.json` (or the
/// failure as `<name>.txt`), and its diagnostics as `<name>.diagnostics.txt` when it has any.
fn check(name: &str, root: &Path, inputs: Value) {
    let goldens = fixtures().join("goldens");
    fs::create_dir_all(&goldens).unwrap();
    let mut files = vec![];
    if root.is_dir() {
        listed(root, root, &mut files);
    }
    files.sort();
    let definition = json!({"id": "app-model", "extractor": "aspire-app-model", "inputs": inputs});
    let cx = Process::new(root).context(root, definition).with_files(files);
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
fn every_fixture_and_input_writes_its_golden_output() {
    let revisions = [
        "branches/before",
        "branches/after",
        "catalogs/before",
        "catalogs/after",
        "file-based",
        "frontend/before",
        "frontend/after",
        "layered",
        "null-conditional",
        "resource-helpers",
        "shared-names",
        "shop/before",
        "shop/after",
        "templated/before",
        "templated/after",
    ];
    for revision in revisions {
        check(&revision.replace('/', "-"), &fixtures().join(revision), json!({}));
    }
    check("layered-tests", &fixtures().join("layered"), json!({"includeTests": true}));
    check(
        "shared-names-tests",
        &fixtures().join("shared-names"),
        json!({"includeTests": true}),
    );
    check("shop-include", &fixtures().join("shop/after"), json!({"include": ["src/**"]}));
    check(
        "shop-exclude",
        &fixtures().join("shop/after"),
        json!({"exclude": ["**/Shop.AppHost/**"]}),
    );
    check(
        "shop-null-inputs",
        &fixtures().join("shop/after"),
        json!({"include": null, "exclude": null, "includeTests": null}),
    );
    check("absent", &fixtures().join("branches"), json!({"include": ["nothing/**"]}));
    check(
        "invalid-include-tests",
        &fixtures().join("shop/after"),
        json!({"includeTests": "yes"}),
    );
    check("invalid-include", &fixtures().join("shop/after"), json!({"include": "src/**"}));
    check("invalid-exclude", &fixtures().join("shop/after"), json!({"exclude": [1]}));
}
