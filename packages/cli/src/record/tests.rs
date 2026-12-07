use super::{Recorded, record};
use serde_json::{Value, json};

const RULES: &str = "format: projections.rules
version: 0
rules:
  # The layering.
  - id: layers
    description: Layers.
    enforcement: required
    never: {select: {from: {kind: package}}, reach: direct}
    exceptions:
      # Kept: still true.
      - from: a
        to: b
        reason: Kept.
      # Gone.
      - from: c
        to: d
        reason: >-
          A reason over
          two lines.
      - {from: 'workspace:old', to: e, reason: Moves with its reason.}
      - from: f
        max: 5
        reason: Counted.
  - id: capabilities
    description: Capabilities.
    enforcement: required
    values: {select: {kind: crate}, field: data.capabilities, none-of: [fs]}
    exceptions:
      - entity: x
        field: data.capabilities
        value: fs
        reason: Gone too.
";

fn result(rule: &str, violations: Value, stale: &[&str], loose: &[&str], moved: Value) -> Value {
    json!({"rule": rule, "coverage": "complete", "outcome": "violation", "takesExceptions": true, "violations": violations,
        "staleExceptions": stale, "looseExceptions": loose, "movedExceptions": moved})
}

fn verification() -> Value {
    json!({"results": [
        result(
            "layers",
            json!([
                {"from": "a", "to": "b", "message": "m", "exception": "/rules/0/exceptions/0"},
                {"from": "workspace:new", "to": "e", "message": "m"},
                {"from": "f", "to": "g", "message": "m", "exception": "/rules/0/exceptions/3"},
                {"from": "f", "to": "h", "message": "m", "exception": "/rules/0/exceptions/3"},
                {"from": "q", "to": "@scope/r", "message": "New."},
                {"from": "s", "to": "t", "message": "Rejected.", "rejectedBy": {"exception": "/rules/0/exceptions/9", "why": "via"}},
            ]),
            &["/rules/0/exceptions/1", "/rules/0/exceptions/2"],
            &["/rules/0/exceptions/3"],
            json!([{"exception": "/rules/0/exceptions/2", "renames": {"workspace:old": "workspace:new"}}]),
        ),
        result("capabilities", json!([{"entity": "y", "field": "data.capabilities", "value": "fs", "message": "m"}]), &["/rules/1/exceptions/0"], &[], json!([])),
    ]})
}

#[test]
fn recording_removes_moves_lowers_and_adds_keeping_comments_and_order() {
    let recorded = record(RULES, &verification(), Some(("workspace-dependencies", "1")), true).unwrap();
    assert_eq!((recorded.removed, recorded.moved, recorded.lowered, recorded.added), (2, 1, 1, 2));
    assert_eq!(recorded.undecided.len(), 1);
    assert_eq!(
        recorded.text,
        "format: projections.rules
version: 0
recorded-with: {extractor: workspace-dependencies, version: '1'}
rules:
  # The layering.
  - id: layers
    description: Layers.
    enforcement: required
    never: {select: {from: {kind: package}}, reach: direct}
    exceptions:
      # Kept: still true.
      - from: a
        to: b
        reason: Kept.
      - {from: workspace:new, to: e, reason: Moves with its reason.}
      - from: f
        max: 2
        reason: Counted.
      - from: q
        to: '@scope/r'
        reason: ''
  - id: capabilities
    description: Capabilities.
    enforcement: required
    values: {select: {kind: crate}, field: data.capabilities, none-of: [fs]}
    exceptions:
      - entity: y
        field: data.capabilities
        value: fs
        reason: ''
"
    );
}

#[test]
fn recording_without_add_pays_down_only_and_updates_the_identity_version() {
    let rules = RULES.replace(
        "version: 0\n",
        "version: 0\nrecorded-with: {extractor: workspace-dependencies, version: '1'}\n",
    );
    let recorded = record(&rules, &verification(), Some(("workspace-dependencies", "2")), false).unwrap();
    assert_eq!(recorded.added, 0);
    assert!(
        recorded
            .text
            .contains("recorded-with: {extractor: workspace-dependencies, version: '2'}")
    );
    // Removing a rule's only exception removes its `exceptions` key, so the file still reads.
    assert!(recorded.text.ends_with("none-of: [fs]}\n"), "{}", recorded.text);
    assert!(!recorded.text.contains("reason: ''"));
}

#[test]
fn recording_refuses_a_partially_covered_or_erring_evaluation() {
    let mut partial = verification();
    partial["results"][1]["coverage"] = json!("partial");
    assert!(record(RULES, &partial, None, false).is_err());
}

/// One rule whose only entry the extraction declares renamed, `workspace:old` to `workspace:new`.
fn renamed(rules: &str, violations: Value) -> Recorded {
    let verification = json!({"results": [result(
        "layers",
        violations,
        &["/rules/0/exceptions/0"],
        &[],
        json!([{"exception": "/rules/0/exceptions/0", "renames": {"workspace:old": "workspace:new"}}]),
    )]});
    record(rules, &verification, None, true).unwrap()
}

const RENAMED_ENDS: &str = "format: projections.rules
version: 0
rules:
  - id: layers
    description: Layers.
    enforcement: required
    never: {select: {from: {kind: package}}, reach: direct}
    exceptions:
      - from: workspace:old
        to: e
        reason: Moves with its reason.
";

#[test]
fn recording_with_add_adds_a_new_violation_on_a_renamed_item_beside_the_moved_entry() {
    let recorded = renamed(
        RENAMED_ENDS,
        json!([
            {"from": "workspace:new", "to": "e", "message": "Moved."},
            {"from": "workspace:new", "to": "z", "message": "New."},
        ]),
    );
    assert_eq!((recorded.removed, recorded.moved, recorded.added), (0, 1, 1));
    assert!(
        recorded.text.ends_with(
            "      - from: workspace:new
        to: e
        reason: Moves with its reason.
      - from: workspace:new
        to: z
        reason: ''
"
        ),
        "{}",
        recorded.text
    );
}

#[test]
fn recording_moves_every_renamed_id_of_a_flow_entry() {
    let rules = RENAMED_ENDS.replace(
        "      - from: workspace:old\n        to: e\n        reason: Moves with its reason.\n",
        "      - {from: 'workspace:old', to: workspace:old, reason: Both ends move.}\n",
    );
    let recorded = renamed(
        &rules,
        json!([{"from": "workspace:new", "to": "workspace:new", "message": "Moved."}]),
    );
    assert_eq!((recorded.moved, recorded.added), (1, 0));
    assert!(
        recorded
            .text
            .ends_with("      - {from: workspace:new, to: workspace:new, reason: Both ends move.}\n"),
        "{}",
        recorded.text
    );
}

#[test]
fn recording_keeps_a_moved_cycles_members_sorted() {
    let rules = "format: projections.rules
version: 0
rules:
  - id: layers
    description: Acyclic.
    enforcement: required
    no-cycles: {select: {kind: depends}}
    exceptions:
      - members: [workspace:nz, workspace:old]
        reason: A known cycle.
";
    // `workspace:new` sorts before `workspace:nz`, though `workspace:old` sorted after it.
    let recorded = renamed(rules, json!([{"members": ["workspace:new", "workspace:nz"], "message": "Moved."}]));
    assert_eq!((recorded.moved, recorded.added), (1, 0));
    assert!(
        recorded.text.contains("      - members: [workspace:new, workspace:nz]\n"),
        "{}",
        recorded.text
    );
}

#[test]
fn recording_against_the_identity_version_already_recorded_changes_nothing() {
    let rules = RENAMED_ENDS.replace(
        "version: 0\n",
        "version: 0\nrecorded-with: {extractor: workspace-dependencies, version: '1'}\n",
    );
    let verification = json!({"results": [result(
        "layers",
        json!([{"from": "workspace:old", "to": "e", "message": "m", "exception": "/rules/0/exceptions/0"}]),
        &[],
        &[],
        json!([]),
    )]});
    let recorded = record(&rules, &verification, Some(("workspace-dependencies", "1")), true).unwrap();
    assert_eq!(recorded.text, rules);
}
