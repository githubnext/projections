//! How many changes a comparison makes, as a person reading its picture
//! counts them: entities and relationships apart, a containment relationship
//! counted with the entity it holds.

use projections_engine::change_counts::{held_by_entity, held_status};
use projections_engine::{ChangeCounts, Extraction, Status, count_changes};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn node(id: &str) -> Value {
    json!({"id": id, "kind": "function", "label": id})
}

fn edge(id: &str, kind: &str, from: &str, to: &str) -> Value {
    json!({"id": id, "kind": kind, "from": from, "to": to})
}

fn extraction(entities: Value, relationships: Value) -> Extraction {
    Extraction::from_json(
        &json!({"protocolVersion": 0, "schema": "graph/v0", "entities": entities, "relationships": relationships}),
        "",
    )
    .unwrap()
}

fn change(collection: &str, status: &str, before: &[&str], after: &[&str]) -> Value {
    json!({"collection": collection, "status": status, "before": before, "after": after})
}

fn counts(entities: &[(&'static str, usize)], relationships: &[(&'static str, usize)]) -> ChangeCounts {
    ChangeCounts {
        entities: entities.iter().copied().collect::<BTreeMap<_, _>>(),
        relationships: relationships.iter().copied().collect::<BTreeMap<_, _>>(),
    }
}

#[test]
fn an_added_entity_and_the_containment_that_holds_it_are_one_change() {
    let before = extraction(json!([node("package")]), json!([]));
    let after = extraction(
        json!([node("package"), node("open"), node("close")]),
        json!([
            edge("package>open", "contains", "package", "open"),
            edge("package>close", "contains", "package", "close"),
        ]),
    );
    let comparison = json!({"changes": [
        change("entities", "added", &[], &["open"]),
        change("entities", "added", &[], &["close"]),
        change("relationships", "added", &[], &["package>open"]),
        change("relationships", "added", &[], &["package>close"]),
    ]});
    let counted = count_changes(&before, &after, &comparison).unwrap();
    assert_eq!(counted, counts(&[("added", 2)], &[]));
    assert_eq!(counted.total(), 2);
}

#[test]
fn an_entity_that_only_moved_counts_once_as_modified() {
    let before = extraction(
        json!([node("a"), node("b"), node("leaf")]),
        json!([edge("a>leaf", "contains", "a", "leaf")]),
    );
    let after = extraction(
        json!([node("a"), node("b"), node("leaf")]),
        json!([edge("b>leaf", "contains", "b", "leaf")]),
    );
    let comparison = json!({"changes": [
        change("relationships", "removed", &["a>leaf"], &[]),
        change("relationships", "added", &[], &["b>leaf"]),
    ]});
    assert_eq!(
        count_changes(&before, &after, &comparison).unwrap(),
        counts(&[("modified", 1)], &[])
    );
}

#[test]
fn a_relationship_that_isnt_containment_counts_as_a_relationship() {
    let before = extraction(json!([node("caller"), node("callee")]), json!([]));
    let after = extraction(
        json!([node("caller"), node("callee")]),
        json!([edge("caller>callee", "calls", "caller", "callee")]),
    );
    let comparison = json!({"changes": [change("relationships", "added", &[], &["caller>callee"])]});
    assert_eq!(count_changes(&before, &after, &comparison).unwrap(), counts(&[], &[("added", 1)]));
}

#[test]
fn a_containment_change_is_held_by_its_entity_only_when_every_relationship_it_names_is_containment() {
    assert_eq!(
        held_by_entity(&[("leaf", true)], Status::Added),
        Some((vec!["leaf"], Status::Modified))
    );
    assert_eq!(
        held_by_entity(&[("leaf", true)], Status::Unchanged),
        Some((vec!["leaf"], Status::Unchanged))
    );
    assert_eq!(held_by_entity(&[("leaf", true), ("callee", false)], Status::Modified), None);
    assert_eq!(held_by_entity(&[], Status::Added), None);
}

#[test]
fn a_change_without_a_collection_fails() {
    let empty = extraction(json!([]), json!([]));
    let comparison = json!({"changes": [{"status": "added", "before": [], "after": []}]});
    let failure = count_changes(&empty, &empty, &comparison).unwrap_err();
    assert_eq!(failure[0].path, "/comparison/changes/0/collection");
}

#[test]
fn an_entity_that_varied_and_moved_counts_once_as_modified() {
    let before = extraction(
        json!([node("a"), node("b"), node("leaf")]),
        json!([edge("a>leaf", "contains", "a", "leaf")]),
    );
    let after = extraction(
        json!([node("a"), node("b"), node("leaf")]),
        json!([edge("b>leaf", "contains", "b", "leaf")]),
    );
    let comparison = json!({"changes": [
        change("entities", "unchanged", &["leaf"], &["leaf"]),
        change("relationships", "removed", &["a>leaf"], &[]),
        change("relationships", "added", &[], &["b>leaf"]),
    ]});
    assert_eq!(
        count_changes(&before, &after, &comparison).unwrap(),
        counts(&[("modified", 1)], &[])
    );
}

#[test]
fn an_entitys_own_change_says_more_than_a_move() {
    assert_eq!(held_status(Status::Unchanged, Status::Modified), Status::Modified);
    assert_eq!(held_status(Status::Added, Status::Modified), Status::Added);
    assert_eq!(held_status(Status::Unchanged, Status::Unchanged), Status::Unchanged);
}
