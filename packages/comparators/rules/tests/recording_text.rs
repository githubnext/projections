//! What `enforce --record` writes as text: IDs plain when YAML reads them back
//! as the same string, a current `recorded-with` left as written, and a moved
//! budget kept when it is already tight.

use projections_comparator_rules::structural::Completeness;
use projections_comparator_rules::structural::Recorded;
use projections_comparator_rules::structural::recording::record;
use serde_json::{Value, json};

fn package(id: &str) -> Value {
    json!({"id": id, "kind": "package", "label": id, "data": {}})
}

fn relationship(from: &str, to: &str) -> Value {
    json!({"id": format!("{from}->{to}"), "kind": "uses", "from": from, "to": to})
}

fn extraction(entities: Vec<Value>, relationships: Vec<Value>) -> Value {
    json!({"protocolVersion": 0, "schema": "graph/v0", "entities": entities, "relationships": relationships})
}

const NEVER: &str = "format: projections.rules
version: 0
rules:
  - id: layers
    description: Layers.
    enforcement: required
    never: {select: {}, reach: direct}
";

#[test]
fn ids_starting_with_a_slash_or_dot_are_plain_and_others_quoted() {
    let extraction = extraction(
        ["/root", ".hidden", "-x", "@x"].map(package).to_vec(),
        vec![relationship("/root", ".hidden"), relationship("-x", "@x")],
    );
    let recording = record(NEVER, &extraction, Completeness::default(), None, true).unwrap();
    assert_eq!(recording.added, 2);
    assert_eq!(
        recording.text,
        format!(
            "{NEVER}    exceptions:
      - from: '-x'
        to: '@x'
        reason: ''
      - from: /root
        to: .hidden
        reason: ''
"
        )
    );
}

#[test]
fn a_current_recorded_with_stays_as_written() {
    let text = NEVER.replace("version: 0\n", "version: 0\nrecorded-with: {extractor: \"deps\", version: \"1\"}\n");
    let extractor = Recorded {
        extractor: "deps".into(),
        version: "1".into(),
    };
    let recording = record(
        &text,
        &extraction(vec![package("a")], vec![]),
        Completeness::default(),
        Some(&extractor),
        false,
    )
    .unwrap();
    assert_eq!(recording.text, text);
}

#[test]
fn a_moved_budget_as_tight_as_its_violations_is_not_lowered() {
    let text = format!(
        "{NEVER}    exceptions:
      - from: 'workspace:old'
        max: 2
        reason: Counted.
"
    );
    let mut renamed = package("workspace:new");
    renamed["previousIds"] = json!(["workspace:old"]);
    let extraction = extraction(
        vec![renamed, package("a"), package("b")],
        vec![relationship("workspace:new", "a"), relationship("workspace:new", "b")],
    );
    let recording = record(&text, &extraction, Completeness::default(), None, false).unwrap();
    assert_eq!((recording.moved, recording.lowered), (1, 0));
    assert_eq!(recording.text, text.replace("'workspace:old'", "workspace:new"));
}
