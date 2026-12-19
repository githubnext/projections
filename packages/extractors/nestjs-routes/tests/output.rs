//! nestjs-routes' output, pinned: the extraction (or failure) and the diagnostics it writes for each fixture and input,
//! byte for byte, so a change to how it is built can prove its output unchanged.

use projections_extractor_nestjs_routes::collect;
use projections_extractor_sdk::{repository_files, testing};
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
    let files = repository_files(root).unwrap();
    let definition = json!({"id": "routes", "extractor": "nestjs-routes", "inputs": inputs});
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
fn nestjs_routes_output_is_pinned() {
    let scratch = tempfile::tempdir().unwrap();
    let root = |name: &str| {
        let root = scratch.path().join(name);
        fs::create_dir_all(&root).unwrap();
        root
    };

    for revision in ["v1", "v2"] {
        let at = root(&format!("orders-{revision}"));
        copy(&fixtures().join("orders").join(revision), &at);
        check(&format!("orders-{revision}"), &at, json!({}));
    }
    let orders = root("orders");
    copy(&fixtures().join("orders/v2"), &orders);
    check("prefix-input", &orders, json!({"globalPrefix": "internal"}));
    check("prefix-none", &orders, json!({"globalPrefix": ""}));
    check("prefix-not-text", &orders, json!({"globalPrefix": 7}));

    let monorepo = root("monorepo");
    copy(&fixtures().join("monorepo"), &monorepo);
    write(
        &monorepo,
        "node_modules/@nestjs/core/router/dummy.controller.ts",
        "import { Controller } from '@nestjs/common';\n@Controller('dependency')\nexport class DependencyController {}\n",
    );
    check("monorepo", &monorepo, json!({}));
    check(
        "selected",
        &monorepo,
        json!({"sources": ["apps/admin/src", "apps/missing", "libs/**/*.controller.ts"]}),
    );
    check("selected-missing", &monorepo, json!({"sources": "apps/missing"}));
    check("selected-none", &monorepo, json!({"sources": []}));
    check("selected-not-typescript", &monorepo, json!({"sources": "package.json"}));

    let empty = root("empty");
    write(&empty, "README.md", "No application yet\n");
    write(&empty, "src/main.ts", "console.log('not yet')\n");
    check("absent", &empty, json!({}));
}
