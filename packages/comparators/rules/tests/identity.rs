//! Identity passes of a file's own: the pairs they make replace additions and
//! removals of the baseline, so the steps leave those out and hold the pairs in
//! one restructure step between the removals and the additions.

use projections_comparator_rules::Comparator;
use serde_json::{Value, json};

fn extraction(entities: &[(&str, &str)]) -> Value {
    json!({
        "protocolVersion": 0,
        "schema": "graph/v0",
        "entities": entities.iter().map(|(id, label)| json!({
            "id": id, "kind": "a", "label": label, "data": {"group": label.to_lowercase()},
        })).collect::<Vec<_>>(),
        "relationships": [],
    })
}

fn compare(rules: &str) -> Result<Value, String> {
    let before = extraction(&[("a:old", "G"), ("a:gone", "Gone")]);
    let after = extraction(&[("a:new", "G"), ("a:fresh", "Fresh")]);
    Comparator::from_yaml(rules)
        .and_then(|comparator| comparator.compare(&before, &after, &json!({})))
        .map_err(|failure| failure[0].to_string())
}

const IDENTITY: &str = "format: projections.comparator
version: 0
identity:
  - name: renamed
    collections: [entities]
    key: '[item.kind, item.data.group]'
";

#[test]
fn pairing_alone_makes_a_valid_comparison() {
    let comparison = compare(IDENTITY).unwrap();
    let paired = comparison["changes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|change| change["id"] == "a:new")
        .unwrap();
    assert_eq!(paired["correspondence"], "declared");
    assert_eq!(paired["before"], json!(["a:old"]));
    assert_eq!(
        comparison["steps"],
        json!([
            {"changes": ["a:gone"], "kind": "remove"},
            {"changes": ["a:new"], "kind": "restructure"},
            {"changes": ["a:fresh"], "kind": "add"},
        ])
    );
}

#[test]
fn step_operations_start_from_the_rebased_steps() {
    // Ranking moves no change between steps: the pair, which has the ID of an
    // addition of the baseline, is in the restructure step it starts in.
    let rules = format!("{IDENTITY}steps:\n  rank: \"change.id == 'a:fresh' ? 0 : null\"\n");
    let comparison = compare(&rules).unwrap();
    assert_eq!(
        comparison["steps"],
        json!([
            {"changes": ["a:fresh"], "kind": "add"},
            {"changes": ["a:gone"], "kind": "remove"},
            {"changes": ["a:new"], "kind": "restructure"},
        ])
    );
}

#[test]
fn rebased_steps_follow_changes_whose_ids_rematching_reassigned() {
    // The baseline removes entity a:old and adds a relationship with the same
    // ID, so it names the relationship's addition a:old~1. Paired, a:old
    // leaves the removals, and the relationship's addition is a:old: it stays
    // an addition, not a removal.
    let mut before = extraction(&[("a:old", "G"), ("a:keep", "Keep")]);
    let mut after = extraction(&[("a:new", "G"), ("a:keep", "Keep")]);
    before["relationships"] = json!([]);
    after["relationships"] = json!([{"id": "a:old", "kind": "uses", "from": "a:new", "to": "a:keep"}]);
    let comparison = Comparator::from_yaml(IDENTITY)
        .and_then(|comparator| comparator.compare(&before, &after, &json!({})))
        .unwrap();
    assert_eq!(
        comparison["steps"],
        json!([
            {"changes": ["a:new"], "kind": "restructure"},
            {"changes": ["a:old"], "kind": "add"},
        ])
    );
}
