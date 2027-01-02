//! The default comparator module, built from the current source, run as the
//! CLI runs it: in this runtime, with the default limits fitted to its input.

use projections_comparator_runtime::{ComparatorModule, DEFAULT_MAX_INPUT_BYTES, Limits};
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

/// Builds the default comparator module as its package's build does, into
/// the target directory its own module test uses, and reads it while holding
/// that directory's lock (see that test's `build`).
fn default_comparator() -> Vec<u8> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let target = root.join("target/comparator-module-test");
    std::fs::create_dir_all(&target).unwrap();
    let lock = std::fs::File::create(target.join("build.lock")).unwrap();
    lock.lock().unwrap();
    let status = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .current_dir(&root)
        .args([
            "rustc",
            "--locked",
            "--release",
            "-p",
            "projections-comparator-default",
            "--target",
            "wasm32-unknown-unknown",
            "--lib",
            "--crate-type",
            "cdylib",
            "--target-dir",
        ])
        .arg(&target)
        .args(["--", "-C", "link-arg=--max-memory=4294967296"])
        .env_remove("RUSTC_WORKSPACE_WRAPPER")
        .env_remove("RUSTC_WRAPPER")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("RUSTFLAGS")
        .status()
        .expect("run cargo");
    assert!(status.success(), "build the default comparator module");
    std::fs::read(target.join("wasm32-unknown-unknown/release/projections_comparator_default.wasm")).unwrap()
}

/// One side of a large Go module's public API, as go-public-api extracts it:
/// `packages` packages, each with exported types and their methods and fields.
/// The after side changes one method's signature and adds one function in
/// some packages.
fn go_module_api(packages: usize, after: bool) -> Value {
    let mut entities = Vec::new();
    let mut relationships = Vec::new();
    let mut declare = |parent: Option<&str>, id: String, kind: &str, label: String, contract: Value, signature: String| {
        if let Some(parent) = parent {
            relationships.push(json!({"id": format!("contains:{parent}->{id}"), "kind": "contains", "from": parent, "to": id, "data": {}, "confidence": "authoritative"}));
        }
        entities.push(json!({"id": id, "kind": kind, "label": label, "confidence": "authoritative",
            "data": {"contract": contract, "signature": signature},
            "evidence": [{"kind": "source", "source": format!("{label}.go"), "location": {"line": 1}}]}));
    };
    for package in 0..packages {
        let path = format!("example.org/forge/modules/area{}/package{package}", package / 20);
        let package_id = format!("go:{path}");
        let changed = after && package % 97 == 0;
        declare(
            None,
            package_id.clone(),
            "package",
            format!("package{package}"),
            json!({"declaration": "package", "term": "package", "visibility": "public"}),
            format!("package package{package}"),
        );
        for kind in 0..6 {
            let type_id = format!("{package_id}.Type{kind}");
            declare(
                Some(&package_id),
                type_id.clone(),
                "type",
                format!("Type{kind}"),
                json!({"declaration": "struct", "term": "type", "visibility": "public", "native": {"comparable": kind % 2 == 0}}),
                format!("type Type{kind} struct"),
            );
            for method in 0..3 {
                let extra = if changed && kind == 0 && method == 0 { ", name string" } else { "" };
                declare(
                    Some(&type_id),
                    format!("{type_id}.Method{method}"),
                    "method",
                    format!("Method{method}"),
                    json!({"declaration": "method", "term": "method", "visibility": "public",
                        "native": {"receiver": "pointer"}, "type": {"text": format!("func(context.Context, int64{extra}) (*Type0, error)")}}),
                    format!("func (*Type{kind}) Method{method}(ctx context.Context, id int64{extra}) (*Type0, error)"),
                );
            }
            for field in 0..2 {
                declare(
                    Some(&type_id),
                    format!("{type_id}.Field{field}"),
                    "field",
                    format!("Field{field}"),
                    json!({"declaration": "field", "term": "field", "visibility": "public", "type": {"text": "int64"}}),
                    format!("Field{field} int64 `json:\"field_{field}\" xorm:\"INDEX\"`"),
                );
            }
        }
        if changed {
            declare(
                Some(&package_id),
                format!("{package_id}.NewFunction"),
                "function",
                "NewFunction".to_owned(),
                json!({"declaration": "function", "term": "func", "visibility": "public", "type": {"text": "func() error"}}),
                "func NewFunction() error".to_owned(),
            );
        }
    }
    json!({"protocolVersion": 0, "schema": "api/v0", "entities": entities, "relationships": relationships, "metadata": {"ecosystem": "go"}})
}

/// A large Go module's API comparison, about 31 MB, is just under the input
/// size at which fuel and output grow. Its memory still follows its size, and
/// the comparator itself stays well within that.
#[test]
fn a_large_go_module_api_compares_within_the_default_limits() {
    let module = ComparatorModule::load(&default_comparator()).unwrap();
    let input = json!({"protocolVersion": 0, "before": go_module_api(580, false), "after": go_module_api(580, true),
        "baseline": {}, "options": {}});
    let bytes = serde_json::to_vec(&input).unwrap().len();
    assert!((30_000_000..DEFAULT_MAX_INPUT_BYTES).contains(&bytes), "{bytes} bytes");
    let comparison = module.compare_scaled(&input, &Limits::default()).unwrap();
    // Six packages change a method and add a function.
    assert_eq!(comparison["changes"].as_array().unwrap().len(), 18);
    // The comparator peaks at about 8 bytes per input byte, well under the limits' rate.
    let tight = Limits {
        max_memory_bytes: 9 * bytes,
        ..Limits::default()
    };
    assert_eq!(module.compare(&input, &tight).unwrap(), comparison);
}
