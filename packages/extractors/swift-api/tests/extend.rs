//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's API convention composed on top of
//! the built-in's default composition, through the public library alone, without changing the built-in. Its stage is
//! the example the README's "Extending" section shows.

use projections_extractor_sdk::{repository_files, testing};
use projections_extractor_swift_api::{Options, Pipeline, STAGE_DECLARATIONS, Stage, declared_name, defaults, extract, retain_symbols};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::Path;

/// The ID of the underscored method the graphs gain.
const UNDERSCORED: &str = "swift:Ledger.Ledger._debugDump()";

/// The team's convention: a declaration whose name starts with an underscore is the package's own, though public.
fn underscored() -> Stage {
    Stage::new("underscored", |database| {
        retain_symbols(&mut database.graphs, |symbol| !declared_name(symbol).starts_with('_'));
        Ok(())
    })
}

/// The convention on top of the built-in.
fn compose(options: &Options) -> Pipeline {
    defaults(options).before(STAGE_DECLARATIONS, [underscored()])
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

/// The extraction `pipeline` make of the graphs.
fn extraction(compose: impl FnOnce(&Options) -> Pipeline) -> Value {
    let root = tempfile::tempdir().unwrap();
    let root = root.path().canonicalize().unwrap();
    fs::create_dir_all(root.join("graphs")).unwrap();
    fs::write(root.join("graphs/Ledger.symbols.json"), graph().to_string()).unwrap();
    let definition = json!({"id": "api", "extractor": "swift-public-api", "inputs": {"symbolGraphPath": "graphs"}});
    let cx = testing::context(&root, definition).with_files(repository_files(&root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose)).unwrap()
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
    let built_in = extraction(defaults);
    let extended = extraction(compose);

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
fn a_composition_naming_a_stage_it_lacks_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "api", "extractor": "swift-public-api", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| defaults(options).after("symbols", [underscored()]))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a stage after `symbols`")
            && error.contains("swift-public-api/graphs, swift-public-api/re-exports, swift-public-api/declarations"),
        "{error}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "api", "extractor": "swift-public-api", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| {
        defaults(options)
            .before(
                "swift-public-api/graphs",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .after("symbols", [underscored()])
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("a stage after `symbols`, which it doesn't have"), "{error}");
}

#[test]
fn the_first_missing_stage_is_reported_and_cannot_be_left_out() {
    let composition = |options: &Options| {
        defaults(options)
            .replace("nope", Stage::new("mine", |_| Ok(())))
            .without("missing nope")
            .before("also-nope", vec![])
    };
    let checked = format!("{:#}", composition(&Options::default()).check().unwrap_err());
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "api", "extractor": "swift-public-api", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, composition).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}

/// The extraction of `graphs` (file name and graph) with `pipeline`.
fn extraction_of(graphs: &[(&str, Value)], compose: impl FnOnce(&Options) -> Pipeline) -> Value {
    let root = tempfile::tempdir().unwrap();
    let root = root.path().canonicalize().unwrap();
    fs::create_dir_all(root.join("graphs")).unwrap();
    for (name, graph) in graphs {
        fs::write(root.join("graphs").join(name), graph.to_string()).unwrap();
    }
    let definition = json!({"id": "api", "extractor": "swift-public-api", "inputs": {"symbolGraphPath": "graphs"}});
    let cx = testing::context(&root, definition).with_files(repository_files(&root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose)).unwrap()
}

/// A fixture's symbol graph, by its path under the swift-public-api fixtures.
fn fixture(path: &str) -> Value {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../swift-public-api/tests/fixtures")
        .join(path);
    serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap()
}

#[test]
fn a_convention_reads_the_declared_name_not_the_qualified_title() {
    // A typealias's title is qualified (`Box.Element`): underscored as `Box._Storage`, the convention still finds it.
    let mut graph = fixture("constrained-extensions/package.symbols/Repro.symbols.json");
    let alias = graph["symbols"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|symbol| symbol["kind"]["identifier"] == "swift.typealias")
        .unwrap();
    alias["pathComponents"] = json!(["Box", "_Storage"]);
    alias["names"]["title"] = json!("Box._Storage");
    let graphs = [("Repro.symbols.json", graph)];
    let built_in = extraction_of(&graphs, defaults);
    let extended = extraction_of(&graphs, compose);
    assert!(items(&built_in, "entities").keys().any(|id| id.contains("_Storage")));
    assert!(!items(&extended, "entities").keys().any(|id| id.contains("_Storage")));
}

#[test]
fn leaving_a_requirement_out_leaves_out_its_default_implementation() {
    // `Account.post(_:)` is a requirement with a default implementation; without the requirement, the default
    // implementation must not stand in its place.
    const REQUIREMENT: &str = "s:6Ledger7AccountP4postyyAA5EntryVKF";
    let graphs = [
        ("Ledger.symbols.json", fixture("compatibility/after.symbols/Ledger.symbols.json")),
        (
            "LedgerCore.symbols.json",
            fixture("compatibility/after.symbols/LedgerCore.symbols.json"),
        ),
    ];
    let requirement = Stage::new("requirement", |database| {
        retain_symbols(&mut database.graphs, |symbol| symbol["identifier"]["precise"] != REQUIREMENT);
        Ok(())
    });
    let built_in = items(&extraction_of(&graphs, defaults), "entities");
    let extended = items(
        &extraction_of(&graphs, |options| defaults(options).before(STAGE_DECLARATIONS, [requirement])),
        "entities",
    );
    assert!(built_in.contains_key("swift:Ledger.Account.post(_:)"), "{:?}", built_in.keys());
    assert!(
        !extended.keys().any(|id| id.starts_with("swift:Ledger.Account.post")),
        "{:?}",
        extended.keys()
    );
    assert!(extended.contains_key("swift:Ledger.Account.id"));
}

#[test]
fn what_is_left_out_is_left_out_of_every_graph() {
    // A symbol rejected in one graph is gone from another's relationships, and so are the members that need it.
    let mut graphs = [
        json!({"symbols": [{"identifier": {"precise": "s:A"}, "pathComponents": ["_Hidden"]}], "relationships": []}),
        json!({
            "symbols": [
                {"identifier": {"precise": "s:B"}, "pathComponents": ["_Hidden", "member"]},
                {"identifier": {"precise": "s:C"}, "pathComponents": ["Visible"]}
            ],
            "relationships": [
                {"kind": "memberOf", "source": "s:B", "target": "s:A", "targetFallback": "_Hidden"},
                {"kind": "conformsTo", "source": "s:C", "target": "s:A", "targetFallback": "_Hidden"},
                {"kind": "conformsTo", "source": "s:C", "target": "s:SQ", "targetFallback": "Swift.Equatable"}
            ]
        }),
    ];
    retain_symbols(&mut graphs, |symbol| !declared_name(symbol).starts_with('_'));
    assert_eq!(graphs[0]["symbols"], json!([]));
    assert_eq!(
        graphs[1]["symbols"],
        json!([{"identifier": {"precise": "s:C"}, "pathComponents": ["Visible"]}])
    );
    assert_eq!(
        graphs[1]["relationships"],
        json!([{"kind": "conformsTo", "source": "s:C", "target": "s:SQ", "targetFallback": "Swift.Equatable"}])
    );
}
