use super::*;
use serde_json::json;

#[test]
fn only_dump_package_needs_trust() {
    assert!(!requires_trust(&json!({})));
    assert!(!requires_trust(&json!({"manifestJsonPath": "dump.json"})));
    assert!(requires_trust(&json!({"manifest": "dump-package"})));
    let invalid = json!({"inputs": {"manifest": "evaluate"}});
    assert!(format!("{:#}", mode(&invalid).unwrap_err()).contains("\"static\" or \"dump-package\""));
}

#[test]
fn local_packages_are_found_relative_to_their_dependent() {
    assert_eq!(local_dir("", "Packages/Core").as_deref(), Some("Packages/Core"));
    assert_eq!(local_dir("Apps/App", "../../Packages/./Core").as_deref(), Some("Packages/Core"));
    assert_eq!(local_dir("", "../Elsewhere"), None);
    assert_eq!(local_dir("", "/absolute"), None);
}

#[test]
fn a_product_named_without_its_package_is_the_local_package_that_declares_it() {
    use projections_extractor_swift_support::manifest::statics;
    let package = |dir: &str, source: &str| Package {
        dir: dir.into(),
        place: if dir.is_empty() { ".".into() } else { dir.into() },
        manifest: statics::read(source).unwrap(),
        how: Read::Static,
    };
    let root = package(
        "",
        "let package = Package(name: \"App\", dependencies: [.package(path: \"Packages/Telemetry\"), .package(path: \"Packages/Other\")], targets: [.target(name: \"App\", dependencies: [\"Metrics\", \"Shared\"])])",
    );
    let telemetry = package(
        "Packages/Telemetry",
        "let package = Package(name: \"Telemetry\", products: [.library(name: \"Metrics\", targets: [\"Metrics\"]), .library(name: \"Shared\", targets: [\"Metrics\"])], targets: [.target(name: \"Metrics\")])",
    );
    let other = package(
        "Packages/Other",
        "let package = Package(name: \"Other\", products: [.library(name: \"Shared\", targets: [\"O\"])], targets: [.target(name: \"O\")])",
    );
    let graph = graph::Graph::build(&[root, telemetry, other], &[]);
    let from = "swiftpm:.:target:App";
    assert!(
        graph
            .relationships
            .iter()
            .any(|edge| edge["from"] == from && edge["to"] == "swiftpm:Packages%2FTelemetry:product:Metrics")
    );
    // Two local packages declare `Shared`, so which one is meant is unknown.
    assert_eq!(graph.unresolved, vec![json!([from, "Shared"])]);
}

#[test]
fn a_target_finds_a_package_by_the_identity_swiftpm_takes_from_its_credentials() {
    use projections_extractor_swift_support::manifest::statics;
    let root = Package {
        dir: "".into(),
        place: ".".into(),
        manifest: statics::read(
            "let package = Package(name: \"App\", dependencies: [.package(url: \"https://canary-swift@bare.example.test\", from: \"1.0.0\")], targets: [.target(name: \"App\", dependencies: [.product(name: \"Kit\", package: \"canary-swift@bare.example.test\"), \"canary-swift@bare.example.test\", .product(name: \"canary-swift@bare.example.test\")])])",
        )
        .unwrap(),
        how: Read::Static,
    };
    let graph = graph::Graph::build(&[root], &[]);
    assert!(graph.unresolved.is_empty(), "{:?}", graph.unresolved);
    let written = serde_json::to_string(&graph.relationships).unwrap();
    assert!(!written.contains("canary-swift"), "{written}");
    assert!(written.contains("bare.example.test"), "{written}");
    // The product, and the by-name dependency and product named without its package (one edge, as they share a
    // name), all reach the package.
    assert_eq!(graph.relationships.len(), 2, "{written}");
}

#[test]
fn a_cleaned_identity_never_takes_a_name_another_package_declares() {
    use projections_extractor_swift_support::manifest::statics;
    let root = Package {
        dir: "".into(),
        place: ".".into(),
        manifest: statics::read(
            "let package = Package(name: \"App\", dependencies: [.package(url: \"https://canary-swift@kit.example.test\", from: \"1.0.0\"), .package(name: \"kit.example.test\", url: \"https://git.example.test/o/real.git\", from: \"2.0.0\")], targets: [.target(name: \"App\", dependencies: [.product(name: \"Real\", package: \"kit.example.test\")])])",
        )
        .unwrap(),
        how: Read::Static,
    };
    let graph = graph::Graph::build(&[root], &[]);
    let to: Vec<&str> = graph.relationships.iter().map(|edge| edge["to"].as_str().unwrap()).collect();
    assert_eq!(to, ["swiftpm:package:real"], "{to:?}");
}

#[test]
fn copies_merged_by_their_cleaned_location_keep_each_condition() {
    use projections_extractor_swift_support::manifest::statics;
    let root = Package {
        dir: "".into(),
        place: ".".into(),
        manifest: statics::read(
            "let package = Package(name: \"App\", dependencies: [.package(url: \"https://one@kit.example.test/o/Kit.git\", from: \"1.0.0\"), .package(url: \"https://two@kit.example.test/o/Kit.git\", from: \"1.0.0\")], targets: [.target(name: \"App\", dependencies: [.product(name: \"Kit\", package: \"kit\", condition: .when(platforms: [.iOS])), .product(name: \"Kit\", package: \"kit\", condition: .when(platforms: [.macOS]))])])",
        )
        .unwrap(),
        how: Read::Static,
    };
    let graph = graph::Graph::build(&[root], &[]);
    let platforms: Vec<String> = graph
        .relationships
        .iter()
        .map(|edge| edge["data"]["platforms"].to_string())
        .collect();
    assert_eq!(platforms.len(), 2, "{platforms:?}");
}
