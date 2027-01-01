//! The Harbor app fixture is a real Xcode 16 project (object version 77) with
//! a synchronized folder, classic groups, an xcconfig, a remote and a local
//! Swift package, and explicit and implicit (linked) dependencies. Xcode
//! builds it, and wrote its `Package.resolved`; `xcodebuild -showBuildSettings`
//! reports the module names asserted here. Regenerate the golden extraction
//! with `PROJECTIONS_UPDATE_GOLDEN=1 cargo test -p projections-extractor-xcode-modules`.

use projections_extractor_sdk::testing::{self, golden};
use projections_extractor_sdk::{Failed, Summaries, repository_files};
use projections_extractor_xcode_modules::collect;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/harbor-app")
        .canonicalize()
        .unwrap()
}

fn extract(inputs: Value) -> Value {
    let root = fixture();
    let files = repository_files(&root).unwrap();
    let definition = json!({"id": "xcode", "extractor": "xcode-modules", "inputs": inputs});
    testing::extract(&testing::context(&root, definition).with_files(files), collect).unwrap()
}

fn find<'a>(items: &'a Value, predicate: impl Fn(&Value) -> bool, what: &str) -> &'a Value {
    items
        .as_array()
        .unwrap()
        .iter()
        .find(|item| predicate(item))
        .unwrap_or_else(|| panic!("no {what}"))
}

const APP: &str = "xcode:Harbor.xcodeproj:target:Harbor";
const KIT: &str = "xcode:Harbor.xcodeproj:target:HarborKit";
const WIDGETS: &str = "xcode:Harbor.xcodeproj:target:Harbor%20Widgets";
const TESTS: &str = "xcode:Harbor.xcodeproj:target:HarborTests";

#[test]
fn reads_targets_modules_dependencies_and_imports() {
    let extraction = extract(json!({}));
    golden(&fixture().parent().unwrap().join("harbor-app.expected.json"), &extraction);
    let entity = |id: &str| find(&extraction["entities"], |e| e["id"] == id, id);
    assert_eq!(entity(WIDGETS)["data"]["module"], "Harbor_Widgets");
    assert_eq!(entity(KIT)["data"]["type"], "framework");
    assert_eq!(entity(KIT)["data"]["imports"], json!(["Foundation", "os"]));
    assert_eq!(entity(APP)["data"]["imports"], json!(["SwiftUI"]));
    let edge = |kind: &str, from: &str, to: &str| {
        find(
            &extraction["relationships"],
            |r| r["kind"] == kind && r["from"] == from && r["to"] == to,
            &format!("{kind} {from} {to}"),
        )["data"]
            .clone()
    };
    assert_eq!(
        edge("depends-on", APP, KIT),
        json!({"explicit": true, "linked": true, "imported": true})
    );
    // Linked without a target dependency: Xcode's implicit dependency.
    assert_eq!(
        edge("depends-on", APP, WIDGETS),
        json!({"explicit": false, "linked": true, "imported": true})
    );
    assert_eq!(
        edge("depends-on", TESTS, APP),
        json!({"explicit": true, "linked": false, "imported": true, "testable": true})
    );
    // Imported, with no declared or linked dependency.
    assert_eq!(
        edge("imports", TESTS, KIT),
        json!({"explicit": false, "linked": false, "imported": true, "testable": true})
    );
    assert_eq!(
        edge("depends-on", KIT, "swiftpm:package:swift-collections"),
        json!({"product": "OrderedCollections", "imported": true})
    );
    assert_eq!(
        edge("depends-on", APP, "swiftpm:package:telemetry"),
        json!({"product": "Telemetry", "imported": true})
    );
    let collections = entity("swiftpm:package:swift-collections");
    assert_eq!(collections["data"]["version"], "1.7.6");
    assert_eq!(collections["data"]["requirement"], "1.1.0..<2.0.0");
    assert_eq!(entity("swiftpm:package:telemetry")["data"]["location"], "Packages/Telemetry");
    // Telemetry's own dependency, pinned for the project.
    assert_eq!(entity("swiftpm:package:swift-log")["data"]["transitive"], true);
}

#[test]
fn imports_can_be_left_out_and_projects_named() {
    let extraction = extract(json!({"imports": false, "projects": ["Harbor.xcodeproj"], "configuration": "Debug"}));
    assert!(
        !extraction["relationships"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["kind"] == "imports")
    );
    let app = find(&extraction["entities"], |e| e["id"] == APP, APP);
    assert_eq!(app["data"]["configuration"], "Debug");
    assert!(app["data"].get("imports").is_none());
    let missing = extract(json!({"projects": ["Other.xcodeproj"]}));
    assert_eq!(missing["entities"], json!([]));
}

#[test]
fn a_local_package_path_can_climb_within_the_repository() {
    let extraction = edited(|project| {
        let reference = "relativePath = Packages/Telemetry;";
        assert!(project.contains(reference));
        project.replace(reference, "relativePath = Packages/../Packages/Telemetry;")
    });
    find(
        &extraction["relationships"],
        |edge| edge["from"] == APP && edge["to"] == "swiftpm:package:telemetry",
        "in-repository local package dependency",
    );
}

#[test]
fn an_out_of_repository_local_package_leaves_the_targets_in_the_graph() {
    let extraction = edited(|project| {
        let reference = "relativePath = Packages/Telemetry;";
        assert!(project.contains(reference));
        // Another reachable package declares Telemetry. It must not stand in for the explicit reference.
        let end = "/* End XCLocalSwiftPackageReference section */";
        assert!(project.contains(end));
        project.replace(reference, "relativePath = ../Packages/Telemetry;").replace(
            end,
            "000000000000000000000001 = {isa = XCLocalSwiftPackageReference; relativePath = Packages/Telemetry;};\n/* End XCLocalSwiftPackageReference section */",
        )
    });
    find(&extraction["entities"], |entity| entity["id"] == APP, "application");
    find(&extraction["entities"], |entity| entity["id"] == KIT, "framework");
    find(
        &extraction["relationships"],
        |edge| edge["from"] == KIT && edge["to"] == "swiftpm:package:swift-collections",
        "unaffected repository package dependency",
    );
    find(
        &extraction["metadata"]["unresolved"],
        |entry| *entry == json!([APP, "Telemetry"]),
        "unresolved local product",
    );
    find(
        &extraction["metadata"]["limitations"],
        |note| {
            note.as_str()
                .is_some_and(|note| note.contains("local Swift package references outside the repository"))
        },
        "unread local package reference",
    );
    assert!(
        extraction["entities"]
            .as_array()
            .unwrap()
            .iter()
            .all(|entity| entity["id"] != "swiftpm:package:telemetry")
    );
}

#[test]
fn a_package_reference_without_isa_leaves_its_product_unresolved() {
    let extraction = edited(|project| {
        let isa = "isa = XCLocalSwiftPackageReference;";
        assert!(project.contains(isa));
        // Another reachable package declares Telemetry. It must not stand in for the incomplete reference.
        let end = "/* End XCLocalSwiftPackageReference section */";
        assert!(project.contains(end));
        project.replace(isa, "").replace(
            end,
            "000000000000000000000001 = {isa = XCLocalSwiftPackageReference; relativePath = Packages/Telemetry;};\n/* End XCLocalSwiftPackageReference section */",
        )
    });
    find(&extraction["entities"], |entity| entity["id"] == APP, "application");
    find(
        &extraction["metadata"]["unresolved"],
        |entry| *entry == json!([APP, "Telemetry"]),
        "product of an incomplete package reference",
    );
}

/// The fixture with its project file edited: `edit` rewrites project.pbxproj.
fn edited(edit: impl Fn(String) -> String) -> Value {
    collect_edited(edit).unwrap()
}

/// The extraction, or failure, of the fixture with its project file edited by `edit`.
fn collect_edited(edit: impl Fn(String) -> String) -> anyhow::Result<Value> {
    run_edited(edit, |cx| collect(cx))
}

/// [`collect_edited`]'s extraction as the extractor writes it, through `Context::finish`.
fn written_edited(edit: impl Fn(String) -> String) -> Value {
    run_edited(edit, |cx| testing::extract(cx, collect)).unwrap()
}

/// What `run` makes of the fixture with its project file edited by `edit`.
fn run_edited(
    edit: impl Fn(String) -> String,
    run: impl FnOnce(&projections_extractor_sdk::Context) -> anyhow::Result<Value>,
) -> anyhow::Result<Value> {
    // One directory per call: tests run in parallel.
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../target/xcode-modules-tests")
        .join(format!("{}-{call}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy(&fixture(), &root);
    let project = root.join("Harbor.xcodeproj/project.pbxproj");
    std::fs::write(&project, edit(std::fs::read_to_string(&project).unwrap())).unwrap();
    let files = repository_files(&root).unwrap();
    let definition = json!({"id": "xcode", "extractor": "xcode-modules", "inputs": {}});
    let extraction = run(&testing::context(&root, definition).with_files(files));
    std::fs::remove_dir_all(&root).unwrap();
    extraction
}

#[test]
fn a_project_file_that_does_not_parse_says_what_to_do_at_it() {
    let error = collect_edited(|text| text[..text.len() / 2].to_owned()).unwrap_err();
    let failed = Failed::summarized(&error, Summaries::Sdk);
    assert_eq!(
        failed.summary,
        "A project.pbxproj isn't an Xcode project file: fix it, or open the project in Xcode to rewrite it"
    );
    let first = failed.first.unwrap();
    assert_eq!(first.path.as_deref(), Some("Harbor.xcodeproj/project.pbxproj"));
    assert!(first.message.starts_with("Not a property list: "), "{}", first.message);
    // A property list whose root isn't a dictionary fails the same way, rather than panicking.
    let error = collect_edited(|_| "()".to_owned()).unwrap_err();
    let failed = Failed::summarized(&error, Summaries::Sdk);
    assert!(
        failed.summary.starts_with("A project.pbxproj isn't an Xcode project file"),
        "{}",
        failed.summary
    );
    assert_eq!(failed.first.unwrap().message, "No objects");
}

fn copy(source: &Path, destination: &Path) {
    std::fs::create_dir_all(destination).unwrap();
    for entry in std::fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &destination.join(entry.file_name()));
        } else {
            std::fs::copy(entry.path(), destination.join(entry.file_name())).unwrap();
        }
    }
}

#[test]
fn a_product_without_its_package_is_the_local_package_that_declares_it_or_unresolved() {
    // Without `package`, as a local package listed as a folder is.
    let without = |text: String| {
        text.replace(
            "\t\t\tpackage = 25614AEF581B3B88D6796DC1 /* XCLocalSwiftPackageReference \"Packages/Telemetry\" */;\n",
            "",
        )
    };
    let extraction = edited(without);
    let edge = find(
        &extraction["relationships"],
        |r| r["from"] == APP && r["data"]["product"] == "Telemetry",
        "Telemetry",
    );
    assert_eq!(edge["to"], "swiftpm:package:telemetry");
    let extraction = edited(|text| without(text).replace("productName = Telemetry;", "productName = Unknown;"));
    assert_eq!(extraction["metadata"]["unresolved"], json!([[APP, "Unknown"]]));
    assert!(
        !extraction["entities"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["id"] == "swiftpm:package:unknown")
    );
}

#[test]
fn an_unresolved_product_that_starts_with_the_integer_mark_is_reported_as_the_project_names_it() {
    let extraction = written_edited(|text| {
        text.replace(
            "\t\t\tpackage = 25614AEF581B3B88D6796DC1 /* XCLocalSwiftPackageReference \"Packages/Telemetry\" */;\n",
            "",
        )
        .replace("productName = Telemetry;", "productName = \"\u{E000}1\";")
    });
    assert_eq!(
        extraction["metadata"]["unresolved"],
        json!([[APP, "\u{E000}1"]]),
        "{}",
        extraction["metadata"]
    );
}

#[test]
fn a_target_named_with_the_integer_mark_is_labelled_as_the_project_names_it() {
    let extraction = written_edited(|text| text.replace("name = \"Harbor Widgets\";", "name = \"\u{E000}1\";"));
    let labels: Vec<&Value> = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| entity["kind"] == "target")
        .map(|entity| &entity["label"])
        .collect();
    assert!(labels.contains(&&json!("\u{E000}1")), "{labels:?}");
}

#[test]
fn a_listed_source_the_revision_lacks_is_a_limitation_not_a_failure() {
    // A generated, gitignored source the Sources build phase lists, as code generators' `.g.swift` files are.
    let extraction = edited(|text| text.replace("path = Berth.swift; sourceTree", "path = Generated/Berth.g.swift; sourceTree"));
    assert_eq!(
        extraction["metadata"]["missingSources"],
        json!(["HarborKit/Generated/Berth.g.swift"])
    );
    let limitations = extraction["metadata"]["limitations"].as_array().unwrap();
    assert!(
        limitations.iter().any(|limitation| limitation
            .as_str()
            .unwrap()
            .starts_with("1 Swift source the projects list isn't in the revision")),
        "{limitations:?}"
    );
    // The target and the imports of the sources it has are still read.
    let kit = find(&extraction["entities"], |e| e["id"] == KIT, KIT);
    assert_eq!(kit["data"]["module"], "HarborKit");
    assert_eq!(kit["data"]["imports"], json!(["Foundation", "os"]));
}
