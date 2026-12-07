//! `packages/schemas/fixtures/verifications.json`: verification documents the
//! rules evaluator made, for the readers of the format (the host, the GitHub
//! Action) to test against rather than documents written by hand. Regenerate it
//! with `UPDATE_VERIFICATIONS=1 cargo test -p projections-comparator-rules --test verifications`.

use projections_comparator_rules::structural::{Completeness, Options, Recorded, Rules};
use serde_json::{Value, json};
use std::path::Path;

fn package(id: &str, data: Value) -> Value {
    json!({"id": id, "kind": "package", "label": id, "data": data})
}

fn relationship(from: &str, to: &str, kind: &str) -> Value {
    json!({"id": format!("{kind}:{from}->{to}"), "kind": kind, "from": from, "to": to})
}

/// A verification document as `projections enforce` assembles it around what the evaluator returns.
fn document(projection: &str, rules: &str, extraction: &Value, completeness: Completeness, options: Options) -> Value {
    let canonical = options.canonical_inputs;
    let mut evaluated = Rules::from_yaml(rules)
        .unwrap_or_else(|failure| panic!("{failure:?}"))
        .enforce(extraction, completeness, options)
        .unwrap();
    json!({
        "format": "projections.verification",
        "version": 0,
        "projection": projection,
        "revision": null,
        "extraction": {
            "digest": null,
            "inputs": {},
            "canonicalInputs": canonical,
            "completenessDeclared": evaluated["completenessDeclared"].take(),
        },
        "rules": {"path": format!(".github/projections/{projection}.rules.yaml"), "digest": evaluated["rulesDigest"].take()},
        "exceptions": evaluated["exceptions"].take(),
        "selectors": evaluated["selectors"].take(),
        "enforcement": evaluated["enforcement"].take(),
        "results": evaluated["results"].take(),
    })
}

/// Every state an exception and a violation can be in: excepted, unexcepted, rejected by an entry's `via` and by its
/// budget, and stale, moved and loose exceptions.
const SERVICES: &str = r#"format: projections.rules
version: 0
rules:
  - id: ui-never-uses-db
    description: The UI reaches the database only through the API.
    enforcement: required
    never: {select: {from: {id: 'ui-*'}, to: {id: db}}, reach: direct}
    exceptions:
      - {from: ui-admin, to: db, reason: The admin console reads the database until it moves to the API.}
      - {from: ui-reports, to: db, via: {kind: bundles}, reason: Only the bundled report reader.}
      - {from: ui-legacy, to: db, reason: The legacy UI is gone.}
      - {from: ui-old, to: db, reason: The dashboard reads the database directly.}
  - id: no-network
    description: Packages make no network calls.
    enforcement: required
    values: {select: {kind: package}, field: data.capabilities, none-of: [fs, net]}
    exceptions:
      - {entity: api, field: data.capabilities, max: 1, reason: The API calls its upstreams.}
  - id: few-dependencies
    description: The API depends on little.
    enforcement: advisory
    never: {select: {from: {id: api}}, reach: direct}
    exceptions:
      - {from: api, max: 2, reason: The API needs the database and nothing else.}
  - id: owned
    description: Every package has an owner.
    enforcement: advisory
    must: {select: {kind: package}, expression: has(item.data.owner), message: "'no owner'"}
  - id: acyclic
    description: No dependency cycles.
    enforcement: required
    no-cycles: {select: {via: {kind: depends}}}
"#;

fn services() -> Value {
    let owned = |capabilities: Value| json!({"owner": "platform", "capabilities": capabilities});
    let mut dashboard = package("ui-dashboard", owned(json!([])));
    dashboard["previousIds"] = json!(["ui-old"]);
    json!({
        "protocolVersion": 0,
        "schema": "graph/v0",
        "entities": [
            package("api", owned(json!(["fs", "net"]))),
            package("db", owned(json!([]))),
            package("ui-admin", owned(json!([]))),
            dashboard,
            package("ui-reports", owned(json!([]))),
            package("ui-settings", json!({"capabilities": ["net"]})),
            package("worker", owned(json!([]))),
        ],
        "relationships": [
            relationship("api", "db", "depends"),
            relationship("db", "worker", "depends"),
            relationship("worker", "db", "depends"),
            relationship("ui-admin", "db", "depends"),
            relationship("ui-dashboard", "db", "depends"),
            relationship("ui-reports", "db", "depends"),
            relationship("ui-settings", "db", "depends"),
        ],
    })
}

fn canonical() -> Options {
    Options {
        canonical_inputs: true,
        ..Options::default()
    }
}

fn verifications() -> Value {
    let recorded = SERVICES.replace(
        "version: 0\n",
        "version: 0\nrecorded-with: {extractor: workspace-dependencies, version: '1'}\n",
    );
    let inconclusive =
        Completeness::parse(&json!({"entities": {"package": {"status": "complete", "fields": {"data.owner": "partial"}}}})).unwrap();
    json!({
        "description": "Verification documents the rules evaluator made (packages/comparators/rules/tests/verifications.rs), keyed by case.",
        "cases": {
            "exceptions": document("services", SERVICES, &services(), Completeness::default(), canonical()),
            "outdated-exceptions": document(
                "services",
                &recorded,
                &services(),
                Completeness::default(),
                Options {
                    extractor: Some(Recorded {
                        extractor: "workspace-dependencies".into(),
                        version: "2".into(),
                    }),
                    ..canonical()
                },
            ),
            "inconclusive": document("services", SERVICES, &services(), inconclusive, canonical()),
            "supplied-extraction": document("services", SERVICES, &services(), Completeness::default(), Options::default()),
        },
    })
}

#[test]
fn the_committed_verification_fixtures_are_current() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/fixtures/verifications.json");
    let expected = serde_json::to_string_pretty(&verifications()).unwrap() + "\n";
    if std::env::var_os("UPDATE_VERIFICATIONS").is_some() {
        std::fs::write(&path, &expected).unwrap();
    }
    let committed = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
    assert!(
        committed == expected,
        "packages/schemas/fixtures/verifications.json is out of date: the evaluator's verification documents changed. \
         Regenerate it with UPDATE_VERIFICATIONS=1 cargo test -p projections-comparator-rules --test verifications"
    );
}

/// The fixtures reach every state their readers present.
#[test]
fn the_fixtures_reach_every_state() {
    let cases = verifications()["cases"].take();
    let results = cases["exceptions"]["results"].as_array().unwrap().clone();
    let violations: Vec<&Value> = results.iter().flat_map(|result| result["violations"].as_array().unwrap()).collect();
    assert!(violations.iter().any(|violation| violation.get("exception").is_some()));
    assert!(
        violations
            .iter()
            .any(|violation| violation.get("exception").is_none() && violation.get("rejectedBy").is_none())
    );
    let whys: Vec<&str> = violations
        .iter()
        .filter_map(|violation| violation["rejectedBy"]["why"].as_str())
        .collect();
    assert!(whys.iter().any(|why| why.contains("outside the entry's `via`")), "{whys:?}");
    assert!(whys.iter().any(|why| why.contains("more than the budget")), "{whys:?}");
    let all = |key: &str| -> Vec<Value> { results.iter().flat_map(|result| result[key].as_array().unwrap().clone()).collect() };
    assert_eq!(
        all("staleExceptions"),
        [json!("/rules/0/exceptions/2"), json!("/rules/0/exceptions/3")]
    );
    assert_eq!(
        all("movedExceptions"),
        [json!({"exception": "/rules/0/exceptions/3", "renames": {"ui-old": "ui-dashboard"}})]
    );
    assert_eq!(all("looseExceptions"), [json!("/rules/2/exceptions/0")]);
    assert_eq!(cases["outdated-exceptions"]["exceptions"]["current"], false);
    assert!(
        cases["inconclusive"]["results"]
            .as_array()
            .unwrap()
            .iter()
            .any(|result| result["outcome"] == "inconclusive")
    );
}
