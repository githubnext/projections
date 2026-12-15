//! terraform-infrastructure's output, pinned: the extraction (or failure) and the diagnostics it writes for each fixture
//! and input, byte for byte, so a change to how it is built can prove its output unchanged.

use projections_extractor_sdk::{repository_files, testing};
use projections_extractor_terraform_infrastructure::collect;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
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
    let files = repository_files(root).unwrap();
    let definition = json!({"id": "infrastructure", "extractor": "terraform-infrastructure", "inputs": inputs});
    let cx = testing::context(root, definition).with_files(files);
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
fn terraform_infrastructure_output_is_pinned() {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    for (name, fixture) in [
        ("aws-base", "aws/base.plan.json"),
        ("aws-head", "aws/head.plan.json"),
        ("opentofu-plan", "opentofu-plan.json"),
        ("opentofu-state", "opentofu-state.json"),
        ("terraform-1.14-plan", "terraform-1.14-plan.json"),
    ] {
        write(root, fixture, &fs::read_to_string(fixtures().join(fixture)).unwrap());
        check(name, root, json!({"planJsonPath": fixture}));
    }
    check("plan-missing", root, json!({"planJsonPath": "plans/missing.json"}));
    check("untrusted", root, json!({}));
    check("untrusted-plan", root, json!({"planPath": "app.tfplan"}));

    write(root, "bad/format.json", "{\"format_version\": \"2.0\"}");
    check("format-unsupported", root, json!({"planJsonPath": "bad/format.json"}));
    write(root, "bad/changes.json", "{\"format_version\": \"1.2\", \"resource_changes\": []}");
    check("plan-without-values", root, json!({"planJsonPath": "bad/changes.json"}));
    write(root, "bad/broken.json", "{\"format_version\": ");
    check("not-json", root, json!({"planJsonPath": "bad/broken.json"}));
    write(root, "empty/state.json", "{\"format_version\": \"1.0\"}");
    check("empty-state", root, json!({"planJsonPath": "empty/state.json"}));
}
