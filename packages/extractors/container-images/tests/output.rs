//! container-images's output, pinned: the extraction (or failure) and the diagnostics it writes for each fixture and
//! input, byte for byte, so a change to how it is built can prove its output unchanged. The graph renderer's
//! `container-images` scenario is the storefront's two revisions; `PROJECTIONS_UPDATE_GOLDEN=1` rewrites it too.

use projections_extractor_container_images::collect;
use projections_extractor_sdk::normalize_extraction;
use projections_extractor_sdk::testing::Process;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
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

/// Every file under `root`, relative to it, with `/` separators, in byte order.
fn files(root: &Path) -> Vec<String> {
    let mut found = vec![];
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let relative = path.strip_prefix(root).unwrap().components();
                found.push(
                    relative
                        .map(|part| part.as_os_str().to_string_lossy())
                        .collect::<Vec<_>>()
                        .join("/"),
                );
            }
        }
    }
    found.sort();
    found
}

/// What collecting `root` with `inputs` writes: the extraction, or the failure as text.
fn run(root: &Path, inputs: &Value) -> (Result<Value, String>, String) {
    let definition = json!({"id": "images", "extractor": "container-images", "inputs": inputs});
    let cx = Process::new(root).context(root, definition).with_files(files(root));
    let result = collect(&cx)
        .and_then(|extraction| cx.finish(extraction))
        .map_err(|error| format!("{error:#}\n"));
    (result, cx.diagnostics())
}

/// Pins what collecting `root` with `inputs` writes: the extraction as `<name>.json` (or the failure as `<name>.txt`),
/// and its diagnostics as `<name>.diagnostics.txt` when it has any.
fn check(name: &str, root: &Path, inputs: Value) {
    let goldens = fixtures().join("goldens");
    fs::create_dir_all(&goldens).unwrap();
    let (result, diagnostics) = run(root, &inputs);
    match result {
        Ok(extraction) => golden_extraction(&goldens, name, &extraction),
        Err(failure) => golden(&goldens.join(format!("{name}.txt")), &failure),
    }
    let file = goldens.join(format!("{name}.diagnostics.txt"));
    if !diagnostics.is_empty() || file.exists() {
        golden(&file, &diagnostics);
    }
}

/// Pins `extraction` as `<name>.json`, after the Engine accepts it as `architecture/v0`.
fn golden_extraction(goldens: &Path, name: &str, extraction: &Value) {
    projections_engine::normalize(extraction, "").unwrap_or_else(|error| panic!("{name}: the Engine rejects it: {error:?}"));
    golden(
        &goldens.join(format!("{name}.json")),
        &format!("{}\n", serde_json::to_string_pretty(extraction).unwrap()),
    );
}

#[test]
fn storefront_at_two_revisions() {
    check("storefront-v1", &fixtures().join("storefront/v1"), json!({}));
    check("storefront-v2", &fixtures().join("storefront/v2"), json!({}));
}

#[test]
fn inputs_select_files_and_approve_registries() {
    let root = fixtures().join("storefront/v1");
    check("storefront-worker-only", &root, json!({"paths": ["worker/**"]}));
    check("storefront-exclude-worker", &root, json!({"exclude": ["worker/**"]}));
    check(
        "storefront-approved-registries",
        &root,
        json!({"approvedRegistries": ["registry.example.com"]}),
    );
}

#[test]
fn errors_and_an_absent_subject() {
    check("broken", &fixtures().join("broken"), json!({}));
    check("none", &fixtures().join("none"), json!({}));
    check("exclude-all", &fixtures().join("storefront/v1"), json!({"exclude": ["**"]}));
    check("ignore-file", &fixtures().join("ignore-file"), json!({}));
    check("invalid-paths", &fixtures().join("storefront/v1"), json!({"paths": []}));
}

/// What a reviewer sees between the two revisions, by ID: the base image's digest, a tool's version and checksum, a
/// checksum changed under the same version, a check dropped, and packages added or unpinned.
#[test]
fn the_revisions_differ_where_a_reviewer_looks() {
    let data = |revision: &str, id: &str| {
        let (extraction, _) = run(&fixtures().join(format!("storefront/{revision}")), &json!({}));
        let extraction = extraction.unwrap();
        let entities = extraction["entities"].as_array().unwrap();
        entities
            .iter()
            .find(|entity| entity["id"] == id)
            .map(|entity| entity["data"].clone())
    };
    let changed = |id: &str, field: &str| (data("v1", id).unwrap()[field].clone(), data("v2", id).unwrap()[field].clone());
    let pin = |revision: &str, stage: &str| {
        let (extraction, _) = run(&fixtures().join(format!("storefront/{revision}")), &json!({}));
        let extraction = extraction.unwrap();
        let edges = extraction["relationships"].as_array().unwrap();
        edges
            .iter()
            .find(|edge| edge["kind"] == "builds-on" && edge["from"] == stage)
            .map(|edge| edge["data"].clone())
            .unwrap()
    };
    assert_ne!(
        pin("v1", "stage:Dockerfile#build")["digest"],
        pin("v2", "stage:Dockerfile#build")["digest"]
    );
    assert_eq!(
        changed("download:Dockerfile#runtime/caddy-linux-amd64", "version"),
        ("2.8.4".into(), "2.9.1".into())
    );
    let health = "download:Dockerfile#runtime/healthcheck";
    assert_eq!(data("v1", health).unwrap()["version"], data("v2", health).unwrap()["version"]);
    assert_ne!(data("v1", health).unwrap()["checksum"], data("v2", health).unwrap()["checksum"]);
    assert_eq!(
        changed("download:worker/Containerfile#python/migrate-linux-amd64", "checked"),
        (true.into(), false.into())
    );
    assert_eq!(
        (
            pin("v1", "stage:worker/Containerfile#python")["pin"].clone(),
            pin("v2", "stage:worker/Containerfile#python")["pin"].clone()
        ),
        ("tag".into(), "none".into())
    );
    assert_eq!(
        changed("package:worker/Containerfile#python/apk/libpq", "pinned"),
        (true.into(), false.into())
    );
    assert!(data("v1", "package:Dockerfile#runtime/apt/jq").is_none());
    assert!(data("v2", "package:Dockerfile#runtime/apt/jq").is_some());
}

/// The graph renderer's `container-images` scenario (its `architecture` presentation) is the storefront's two
/// revisions, as the runner normalizes them.
#[test]
fn the_architecture_renderer_scenario_is_this_extractor_s_output() {
    let renderer = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../renderers/graph/fixtures");
    for (revision, name) in [("v1", "container-images-before.json"), ("v2", "container-images-after.json")] {
        let (extraction, _) = run(&fixtures().join("storefront").join(revision), &json!({}));
        let extraction = normalize_extraction(&extraction.unwrap()).unwrap();
        projections_extractor_sdk::testing::golden(&renderer.join(name), &extraction);
    }
}
