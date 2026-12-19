//! What a tool an extractor runs receives without the definition granting it.

use projections_extractor_sdk::Context;
use serde_json::json;
use std::collections::BTreeMap;

#[test]
fn tools_get_the_runners_temporary_directory_and_toolchain_caches_without_a_grant() {
    let root = tempfile::tempdir().unwrap();
    let request = json!({"protocolVersion": 0,
        "projection": {"id": "t", "definition": {"id": "t", "extractor": "t", "renderer": "graph"}},
        "repository": {"mode": "materialized", "root": root.path(),
            "revision": {"kind": "commit", "ref": "0".repeat(40), "commit": "0".repeat(40), "dirty": false}},
        "capabilities": {"trusted": false, "network": false}});
    let process = BTreeMap::from(
        [
            ("TMPDIR", "/run/extraction"),
            ("TMP", "/run/extraction"),
            ("TEMP", "/run/extraction"),
            ("GOCACHE", "/home/dev/.cache/projections/toolchains/go-build"),
            ("GOMODCACHE", "/home/dev/.cache/projections/toolchains/go-modules"),
            ("CARGO_TARGET_DIR", "/home/dev/.cache/projections/toolchains/cargo-target/k"),
            ("PROJECTIONS_TOOLCHAIN_CACHES", "GOCACHE,GOMODCACHE,CARGO_TARGET_DIR"),
            ("HOME", "/home/dev"),
        ]
        .map(|(name, value)| (name.to_owned(), value.to_owned())),
    );
    let cx = Context::new("t", request).unwrap().with_environment(process);
    let environment = cx.environment(&[]);
    for name in ["TMPDIR", "TMP", "TEMP"] {
        assert_eq!(environment[name], "/run/extraction", "{name}");
    }
    assert_eq!(environment["GOCACHE"], "/home/dev/.cache/projections/toolchains/go-build");
    assert_eq!(environment["GOMODCACHE"], "/home/dev/.cache/projections/toolchains/go-modules");
    assert_eq!(
        environment["CARGO_TARGET_DIR"],
        "/home/dev/.cache/projections/toolchains/cargo-target/k"
    );
    assert_eq!(environment["PROJECTIONS_TOOLCHAIN_CACHES"], "GOCACHE,GOMODCACHE,CARGO_TARGET_DIR");
    assert!(!environment.contains_key("HOME"), "only what the definition grants");
}

#[test]
fn tools_get_windows_machine_locations_and_user_folder_stand_ins_the_extractor_received() {
    let root = tempfile::tempdir().unwrap();
    let request = json!({"protocolVersion": 0,
        "projection": {"id": "t", "definition": {"id": "t", "extractor": "t", "renderer": "graph"}},
        "repository": {"mode": "materialized", "root": root.path(),
            "revision": {"kind": "commit", "ref": "0".repeat(40), "commit": "0".repeat(40), "dirty": false}},
        "capabilities": {"trusted": false, "network": false}});
    let process = BTreeMap::from(
        [
            ("ProgramFiles", r"C:\Program Files"),
            ("ProgramFiles(x86)", r"C:\Program Files (x86)"),
            ("ProgramData", r"C:\ProgramData"),
            ("APPDATA", r"C:\Temp\projections-extraction-1-0\appdata"),
            ("USERPROFILE", r"D:\Profiles\dev"),
        ]
        .map(|(name, value)| (name.to_owned(), value.to_owned())),
    );
    let environment = Context::new("t", request).unwrap().with_environment(process).environment(&[]);
    assert_eq!(environment["ProgramFiles(x86)"], r"C:\Program Files (x86)");
    assert_eq!(environment["ProgramData"], r"C:\ProgramData");
    assert_eq!(environment["APPDATA"], r"C:\Temp\projections-extraction-1-0\appdata");
    assert!(!environment.contains_key("USERPROFILE"), "only what the definition grants");
}

#[test]
fn a_custom_extractor_reads_its_cache_directory_from_the_request() {
    let root = tempfile::tempdir().unwrap();
    let request = |cache: serde_json::Value| {
        let mut request = json!({"protocolVersion": 0,
            "projection": {"id": "t", "definition": {"id": "t", "renderer": "graph"}},
            "repository": {"mode": "in-place", "root": root.path(),
                "revision": {"kind": "commit", "ref": "HEAD", "commit": "0".repeat(40), "dirty": false}},
            "capabilities": {"trusted": true, "network": false}});
        if !cache.is_null() {
            request["cache"] = cache;
        }
        Context::new("t", request).unwrap()
    };
    let cx = request(json!({"directory": "/home/dev/.cache/projections/extractor-caches/k"}));
    assert_eq!(
        cx.cache_directory(),
        Some(std::path::PathBuf::from("/home/dev/.cache/projections/extractor-caches/k"))
    );
    assert_eq!(request(serde_json::Value::Null).cache_directory(), None);
}
