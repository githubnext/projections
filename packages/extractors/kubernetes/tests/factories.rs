//! The helpers work as their inputs do: they reject what the definition's inputs reject, before they read anything.

use projections_extractor_kubernetes::{Manifest, Options, defaults, extract, options};
use serde_json::json;

#[test]
fn extract_rejects_the_namespace_the_input_rejects_before_it_reads_anything() {
    // Manifests that can't be read, and a composition naming a stage it lacks: either would fail otherwise.
    let unreadable = [Manifest::rendered("rendered.yaml", "kind: [".to_owned())];
    for namespace in ["", " ", "a\0b"] {
        let input = format!("{:#}", options(&json!({"inputs": {"namespace": namespace}})).unwrap_err());
        let read = extract(&unreadable, Some(namespace), defaults(&Options::default())).unwrap_err();
        assert_eq!(format!("{read:#}"), input, "{namespace:?}");
        let composed = extract(&[], Some(namespace), defaults(&Options::default()).without("nope")).unwrap_err();
        assert_eq!(format!("{composed:#}"), input, "{namespace:?}");
    }
}

#[test]
fn a_manifest_glob_beside_the_project_reads_what_it_finds() {
    let root = std::env::temp_dir().join(format!("projections-kubernetes-sibling-{}", std::process::id()));
    let config = "apiVersion: v1\nkind: ConfigMap\nmetadata:\n  name: settings\n  namespace: default\n";
    for (file, text) in [
        ("packages/app/README.md", "app"),
        ("packages/shared/config.yaml", config),
        ("packages/shared/chart/Chart.yaml", "apiVersion: v2\nname: shared\nversion: 0.1.0\n"),
        ("packages/shared/chart/templates/config.yaml", config),
    ] {
        std::fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
        std::fs::write(root.join(file), text).unwrap();
    }
    let extract_with = |paths: &str, exclude: &[&str]| {
        let request = serde_json::json!({
            "protocolVersion": 0,
            "projection": {"id": "resources", "definition": {"id": "resources", "extractor": "kubernetes-resources",
                "inputs": {"paths": [paths], "exclude": exclude}}},
            "repository": {"mode": "materialized", "root": &root, "project": "packages/app",
                "revision": {"kind": "commit", "ref": "HEAD", "commit": "c", "dirty": false}},
            "capabilities": {"trusted": false, "network": false},
        });
        let cx = projections_extractor_sdk::Context::new("kubernetes-resources", request).unwrap();
        projections_extractor_sdk::testing::extract(&cx, |cx| projections_extractor_kubernetes::collect(cx, defaults))
    };
    let extract = |paths: &str| extract_with(paths, &[]);
    let beside = extract("../shared/*.yaml");
    // A chart's templates beside the project are told as the project's are: skipped, not read as manifests.
    let charted = extract("../shared/**/*.yaml");
    // However the glob spells its climb: the chart is told by the files its resolved path holds.
    let spelled = extract("./../shared/chart/templates/*.yaml");
    // An exclusion is resolved as the inclusion is: the same glob, however it climbs, leaves out what it selects.
    let glob = "../../packages/shared/*.yaml";
    let excluded = extract_with(glob, &[glob]);
    std::fs::remove_dir_all(&root).unwrap();
    // Present, and read: never manifests found but left unread.
    let beside = beside.unwrap();
    assert_eq!(beside["presence"], "present", "{beside}");
    assert_eq!(beside["metadata"]["objects"], 1, "{beside}");
    let charted = charted.unwrap();
    assert_eq!(charted["metadata"]["objects"], 1, "{charted}");
    assert!(
        charted["metadata"]["limitations"].to_string().contains("Helm charts' templates"),
        "{charted}"
    );
    let spelled = spelled.unwrap();
    assert_eq!(spelled["metadata"]["objects"], 0, "{spelled}");
    assert!(
        spelled["metadata"]["limitations"].to_string().contains("Helm charts' templates"),
        "{spelled}"
    );
    let excluded = excluded.unwrap();
    assert_eq!(excluded["metadata"]["objects"], 0, "{excluded}");
}
