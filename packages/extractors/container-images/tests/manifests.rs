//! Layers and sizes from the manifests of digest-pinned base images, read from saved manifests, which runs nothing and
//! fetches nothing. A manifest is used only when the sha256 of its bytes is its digest, and nothing a registry writes
//! but what is counted reaches the extraction.

use projections_extractor_container_images::{collect, programs, requires_trust};
use projections_extractor_sdk::testing::{Process, Runner};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/manifests")
}

fn goldens() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/goldens")
}

const SAVED: &str = ".container-manifests";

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
                let parts: Vec<String> = relative.map(|part| part.as_os_str().to_string_lossy().into_owned()).collect();
                found.push(parts.join("/"));
            }
        }
    }
    found.sort();
    found
}

/// What collecting `root` with `inputs` in `process` writes: the extraction, or the failure as text, and the
/// diagnostics.
fn run(process: &Process, root: &Path, inputs: Value) -> (Result<Value, String>, String) {
    let definition = json!({"id": "images", "extractor": "container-images", "inputs": inputs});
    let cx = process.context(root, definition).with_files(files(root));
    let result = collect(&cx)
        .and_then(|extraction| cx.finish(extraction))
        .map_err(|error| format!("{error:#}"));
    (result, cx.diagnostics())
}

/// Compares `actual` with the golden `name`, or writes it with `PROJECTIONS_UPDATE_GOLDEN=1`.
fn golden(name: &str, actual: &str) {
    let path = goldens().join(name);
    if std::env::var("PROJECTIONS_UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::write(&path, actual).unwrap();
        return;
    }
    let expected = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    assert!(
        expected == actual,
        "{} differs; set PROJECTIONS_UPDATE_GOLDEN=1 to accept:\n{actual}",
        path.display()
    );
}

fn pinned(name: &str, extraction: &Value, diagnostics: &str) {
    projections_engine::normalize(extraction, "").unwrap_or_else(|error| panic!("{name}: the Engine rejects it: {error:?}"));
    golden(
        &format!("{name}.json"),
        &format!("{}\n", serde_json::to_string_pretty(extraction).unwrap()),
    );
    golden(&format!("{name}.diagnostics.txt"), diagnostics);
}

/// The `builds-on` data of `stage` in `extraction`.
fn builds_on<'e>(extraction: &'e Value, stage: &str) -> &'e Value {
    let edges = extraction["relationships"].as_array().unwrap();
    let id = format!("stage:Dockerfile#{stage}");
    let edge = edges.iter().find(|edge| edge["kind"] == "builds-on" && edge["from"] == id.as_str());
    &edge.unwrap_or_else(|| panic!("no builds-on from {id}"))["data"]
}

/// A process whose tools run with a counter of their attempts, failing each.
fn counting() -> (Process, Arc<Mutex<Vec<Vec<String>>>>) {
    let calls = Arc::new(Mutex::new(vec![]));
    let recorded = Arc::clone(&calls);
    let runner: Arc<Runner> = Arc::new(move |argv: &[String], _: &Path| {
        recorded.lock().unwrap().push(argv.to_vec());
        Err(anyhow::anyhow!("no tool should run"))
    });
    let mut process = Process::new(&fixture());
    process.runner = Some(runner);
    (process, calls)
}

#[test]
fn saved_manifests_give_each_pinned_stage_its_layers_and_size() {
    let (process, calls) = counting();
    let (extraction, diagnostics) = run(&process, &fixture(), json!({"manifestsPath": SAVED}));
    let extraction = extraction.unwrap();
    assert!(calls.lock().unwrap().is_empty(), "reading saved manifests runs nothing");
    pinned("manifests-saved", &extraction, &diagnostics);

    // An image manifest: its layers and their compressed bytes in all.
    let single = builds_on(&extraction, "single");
    assert_eq!(single["layers"], 3);
    assert_eq!(single["size"], 3_623_807 + 1_048_576 + 512);
    assert_eq!(single["mediaType"], "application/vnd.oci.image.manifest.v1+json");
    // An index: its platforms, and the layers of the one the stage asks for.
    let picked = builds_on(&extraction, "picked");
    assert_eq!(picked["mediaType"], "application/vnd.oci.image.index.v1+json");
    assert_eq!(picked["platforms"], json!(["linux/amd64", "linux/arm64/v8"]));
    assert_eq!((picked["layers"].clone(), picked["size"].clone()), (json!(2), json!(4_250_000)));
    let unpicked = builds_on(&extraction, "unpicked");
    assert_eq!(unpicked["platforms"], picked["platforms"]);
    assert!(unpicked.get("layers").is_none(), "{unpicked}");
    // A platform the index doesn't list, a digest its bytes aren't, a manifest not saved, and a tag: nothing, noted.
    for stage in ["mismatch", "absent", "tagged"] {
        assert!(builds_on(&extraction, stage).get("layers").is_none(), "{stage}");
    }
    assert!(builds_on(&extraction, "unlisted").get("layers").is_none());
    for note in [
        "Skipped the manifest sha256:ba475165b1d3… of the FROM on line 5 in Dockerfile, which has no manifest for linux/s390x.",
        "Skipped the manifest sha256:abababababab… of the FROM on line 6 in Dockerfile, whose sha256 isn't its digest.",
        "Skipped the manifest sha256:cdcdcdcdcdcd… of the FROM on line 7 in Dockerfile, which inputs.manifestsPath doesn't hold.",
    ] {
        assert!(diagnostics.contains(note), "{note}\n{diagnostics}");
    }
    let limitations = extraction["metadata"]["limitations"].to_string();
    assert!(limitations.contains("Layers and sizes are shown only for base images pinned by a sha256 digest"));
    assert!(!limitations.contains("layers and sizes aren't shown"));
    // Nothing of the registry's but what is counted: no URL, credential or annotation.
    let text = extraction.to_string() + &diagnostics;
    for secret in [
        "fixture-secret",
        "fixture-token",
        "fixture-user",
        "example.test/blob",
        "source.example.test",
        "annotations",
    ] {
        assert!(!text.contains(secret), "{secret} reached the output");
    }
}

#[test]
fn without_manifests_nothing_is_looked_up_and_nothing_runs() {
    let (process, calls) = counting();
    let (extraction, diagnostics) = run(&process, &fixture(), json!({}));
    let extraction = extraction.unwrap();
    assert!(calls.lock().unwrap().is_empty());
    assert!(builds_on(&extraction, "single").get("layers").is_none());
    assert!(diagnostics.is_empty(), "{diagnostics}");
    let limitations = extraction["metadata"]["limitations"].to_string();
    assert!(limitations.contains("the image's layers and sizes aren't shown"));
    assert!(!requires_trust(&json!({})) && programs(&json!({})).is_empty());
    let saved = json!({"manifestsPath": SAVED});
    assert!(!requires_trust(&saved) && programs(&saved).is_empty());
}

#[test]
fn a_manifest_past_the_limit_is_skipped_unread() {
    use projections_extractor_containerfile::manifests::MAX_MANIFEST_BYTES;
    let root = std::env::temp_dir().join(format!("container-images-oversize-{}", std::process::id()));
    let saved = root.join("m/sha256");
    fs::create_dir_all(&saved).unwrap();
    let hex = "e".repeat(64);
    fs::write(saved.join(&hex), vec![b' '; MAX_MANIFEST_BYTES + 1]).unwrap();
    fs::write(root.join("Dockerfile"), format!("FROM registry.example.test/big@sha256:{hex}\n")).unwrap();
    let (extraction, diagnostics) = run(&Process::new(&root), &root, json!({"manifestsPath": "m"}));
    fs::remove_dir_all(&root).unwrap();
    extraction.unwrap();
    let note = format!(
        "Skipped the manifest sha256:eeeeeeeeeeee… of the FROM on line 1 in Dockerfile, which is larger than {MAX_MANIFEST_BYTES} bytes."
    );
    assert!(diagnostics.contains(&note), "{diagnostics}");
}

#[test]
fn a_manifests_path_outside_the_revision_is_refused() {
    for path in ["../manifests", "/etc", "m/../../x"] {
        let (failure, _) = run(&Process::new(&fixture()), &fixture(), json!({"manifestsPath": path}));
        assert!(
            failure.unwrap_err().contains("inputs.manifestsPath isn't a folder of the revision"),
            "{path}"
        );
    }
}
