//! The extension conformance test (docs/design/decomposable-built-ins.md): a team's API convention composed on top of
//! the built-in's default composition, through the public library alone, without changing the built-in. Its pass is
//! the example the README's "Extending" section shows.

use projections_extractor_sdk::{repository_files, testing};
use projections_extractor_swift_api::{PASS_DECLARATIONS, Pass, Passes, defaults, extract, retain_symbols};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::Path;

/// The ID of the underscored method the graphs gain.
const UNDERSCORED: &str = "swift:Ledger.Ledger._debugDump()";

/// The team's convention: a declaration whose name starts with an underscore is the package's own, though public.
fn underscored() -> Pass {
    Pass::new("underscored", |database| {
        retain_symbols(&mut database.graphs, |symbol| {
            !symbol["names"]["title"].as_str().is_some_and(|name| name.starts_with('_'))
        });
        Ok(())
    })
}

/// The convention on top of the built-in.
fn compose() -> Passes {
    defaults().before(PASS_DECLARATIONS, [underscored()])
}

/// The `Ledger` module's symbol graph from the compatibility fixture, with a public `Ledger._debugDump()` method beside
/// `Ledger.record(_:)`.
fn graph() -> Value {
    let fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../swift-public-api/tests/fixtures/compatibility/after.symbols/Ledger.symbols.json");
    let mut graph: Value = serde_json::from_str(&fs::read_to_string(fixture).unwrap()).unwrap();
    let record = graph["symbols"]
        .as_array()
        .unwrap()
        .iter()
        .find(|symbol| symbol["pathComponents"] == json!(["Ledger", "record(_:)"]))
        .cloned()
        .unwrap();
    let usr = record["identifier"]["precise"].as_str().unwrap().to_owned();
    let mut dump = record;
    dump["identifier"]["precise"] = json!("s:6Ledger0A0C10_debugDumpyyF");
    dump["pathComponents"] = json!(["Ledger", "_debugDump()"]);
    dump["names"] = json!({"title": "_debugDump()"});
    dump["declarationFragments"] = json!([
        {"kind": "keyword", "spelling": "func"},
        {"kind": "text", "spelling": " "},
        {"kind": "identifier", "spelling": "_debugDump"},
        {"kind": "text", "spelling": "()"}
    ]);
    dump["functionSignature"] = json!({});
    let membership = graph["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .find(|relationship| relationship["source"] == usr.as_str() && relationship["kind"] == "memberOf")
        .cloned()
        .unwrap();
    let mut member = membership;
    member["source"] = json!("s:6Ledger0A0C10_debugDumpyyF");
    graph["symbols"].as_array_mut().unwrap().push(dump);
    graph["relationships"].as_array_mut().unwrap().push(member);
    graph
}

/// The extraction `passes` make of the graphs.
fn extraction(passes: Passes) -> Value {
    let root = tempfile::tempdir().unwrap();
    let root = root.path().canonicalize().unwrap();
    fs::create_dir_all(root.join("graphs")).unwrap();
    fs::write(root.join("graphs/Ledger.symbols.json"), graph().to_string()).unwrap();
    let definition = json!({"id": "api", "extractor": "swift-public-api", "inputs": {"symbolGraphPath": "graphs"}});
    let cx = testing::context(&root, definition).with_files(repository_files(&root).unwrap());
    testing::extract(&cx, |cx| extract(cx, passes)).unwrap()
}

/// The items of `kind` by ID.
fn items(extraction: &Value, kind: &str) -> Map<String, Value> {
    extraction[kind]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| (item["id"].as_str().unwrap().to_owned(), item.clone()))
        .collect()
}

#[test]
fn a_teams_api_convention_composes_on_the_default() {
    let built_in = extraction(defaults());
    let extended = extraction(compose());

    // The built-in shows the underscored method; the convention leaves it out, and what refers to it.
    let (entities, relationships) = (items(&built_in, "entities"), items(&built_in, "relationships"));
    assert!(entities.contains_key(UNDERSCORED), "{:?}", entities.keys());
    assert!(!items(&extended, "entities").contains_key(UNDERSCORED));

    // Everything else is as the built-in draws it.
    let mut expected = entities;
    expected.remove(UNDERSCORED);
    assert_eq!(items(&extended, "entities"), expected);
    let mut expected = relationships;
    expected.retain(|_, relationship| relationship["from"] != UNDERSCORED && relationship["to"] != UNDERSCORED);
    assert_eq!(items(&extended, "relationships"), expected);
}

#[test]
fn a_composition_naming_a_pass_it_lacks_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "api", "extractor": "swift-public-api", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, defaults().after("symbols", [underscored()])).unwrap_err().to_string();
    assert!(
        error.contains("a pass after `symbols`") && error.contains("graphs, declarations"),
        "{error}"
    );
}
