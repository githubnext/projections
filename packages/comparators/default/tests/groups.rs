//! Groups of identical changes (`groups`): the default rule, over comparisons
//! the Engine checks.

use projections_comparator_default::groups::{MINIMUM, identical};
use projections_comparator_default::{baseline, compare};
use projections_engine::{Extraction, normalize};
use serde_json::{Value, json};

fn entity(id: &str, kind: &str, data: Value) -> Value {
    json!({"id": id, "kind": kind, "label": id, "data": data})
}

fn relationship(id: &str, kind: &str, from: &str, to: &str, data: Value) -> Value {
    json!({"id": id, "kind": kind, "from": from, "to": to, "data": data})
}

fn graph(entities: Vec<Value>, relationships: Vec<Value>) -> Value {
    normalize(
        &json!({"protocolVersion": 0, "schema": "graph/v0", "entities": entities, "relationships": relationships}),
        "",
    )
    .unwrap()
}

/// The comparison's groups, each as its members.
fn groups(before: &Value, after: &Value) -> Vec<Vec<String>> {
    let comparison = compare(before, after, &json!({})).unwrap();
    comparison["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|group| {
            let members: Vec<String> = serde_json::from_value(group["changes"].clone()).unwrap();
            assert_eq!(group["id"], json!(members[0]), "a group's ID is its first member's");
            members
        })
        .collect()
}

fn routes(count: usize) -> Vec<Value> {
    (0..count)
        .map(|index| entity(&format!("route:{index:02}"), "route", json!({})))
        .collect()
}

fn middleware() -> Vec<Value> {
    vec![
        entity("middleware:requireAuth", "middleware", json!({})),
        entity("middleware:rateLimit", "middleware", json!({})),
    ]
}

fn call(route: usize, to: &str, data: Value) -> Value {
    relationship(&format!("calls:{route:02}:{to}"), "calls", &format!("route:{route:02}"), to, data)
}

/// Forty routes gain the same call; one gains a call to another middleware of
/// the same kind; two existing calls move to a 1,000 ms timeout from different
/// values.
fn middleware_fixture() -> (Value, Value) {
    let auth = "middleware:requireAuth";
    let mut entities = routes(43);
    entities.extend(middleware());
    let before = graph(
        entities.clone(),
        vec![
            call(41, auth, json!({"timeoutMs": 500})),
            call(42, auth, json!({"timeoutMs": 2000})),
        ],
    );
    let mut calls: Vec<Value> = (0..40).map(|route| call(route, auth, json!({}))).collect();
    calls.push(call(40, "middleware:rateLimit", json!({})));
    calls.push(call(41, auth, json!({"timeoutMs": 1000})));
    calls.push(call(42, auth, json!({"timeoutMs": 1000})));
    (before, graph(entities, calls))
}

#[test]
fn forty_identical_calls_group_and_the_three_that_differ_stay_apart() {
    let (before, after) = middleware_fixture();
    let comparison = compare(&before, &after, &json!({})).unwrap();
    assert_eq!(comparison["changes"].as_array().unwrap().len(), 43, "every change is still listed");
    let found = groups(&before, &after);
    let expected: Vec<String> = (0..40).map(|route| format!("calls:{route:02}:middleware:requireAuth")).collect();
    assert_eq!(found, vec![expected]);
}

#[test]
fn groups_are_the_same_whatever_order_the_changes_are_in() {
    let (before, after) = middleware_fixture();
    let typed = |value: &Value| Extraction::from_json(value, "").unwrap();
    let (before, after) = (typed(&before), typed(&after));
    let comparison = baseline(&before, &after).unwrap();
    let mut changes = comparison.changes.clone();
    let expected = identical(&before, &after, &changes);
    changes.reverse();
    assert_eq!(identical(&before, &after, &changes), expected);
    changes.rotate_left(17);
    assert_eq!(identical(&before, &after, &changes), expected);
    assert_eq!(comparison.groups, Some(expected));
}

#[test]
fn groups_never_mix_statuses() {
    let auth = "middleware:requireAuth";
    let mut entities = routes(8);
    entities.extend(middleware());
    let before = graph(entities.clone(), (4..8).map(|route| call(route, auth, json!({}))).collect());
    let after = graph(entities, (0..4).map(|route| call(route, auth, json!({}))).collect());
    let found = groups(&before, &after);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0], (0..4).map(|route| format!("calls:{route:02}:{auth}")).collect::<Vec<_>>());
    assert_eq!(found[1], (4..8).map(|route| format!("calls:{route:02}:{auth}")).collect::<Vec<_>>());
}

#[test]
fn fewer_than_the_minimum_never_group() {
    let auth = "middleware:requireAuth";
    let mut entities = routes(MINIMUM);
    entities.extend(middleware());
    let before = graph(entities.clone(), Vec::new());
    let fewer = graph(
        entities.clone(),
        (0..MINIMUM - 1).map(|route| call(route, auth, json!({}))).collect(),
    );
    assert_eq!(groups(&before, &fewer), Vec::<Vec<String>>::new());
    let enough = graph(entities, (0..MINIMUM).map(|route| call(route, auth, json!({}))).collect());
    assert_eq!(groups(&before, &enough).len(), 1);
}

#[test]
fn renamed_items_never_group() {
    fn ids(prefix: &'static str) -> impl Iterator<Item = String> {
        (0..5).map(move |index| format!("{prefix}:{index}"))
    }
    let before = graph(
        ids("old").map(|id| entity(&id, "job", json!({"minutes": 10}))).collect(),
        Vec::new(),
    );
    let after = graph(
        ids("new")
            .zip(ids("old"))
            .map(|(id, old)| {
                let mut renamed = entity(&id, "job", json!({"minutes": 15}));
                renamed["label"] = json!(old);
                renamed["previousIds"] = json!([old]);
                renamed
            })
            .collect(),
        Vec::new(),
    );
    let comparison = compare(&before, &after, &json!({})).unwrap();
    assert!(
        comparison["changes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|change| change["correspondence"] == "declared")
    );
    assert_eq!(comparison["groups"], json!([]));
}

/// A workflow's jobs, each in it, with their timeouts.
fn workflow(jobs: &[(&str, &str, Value)]) -> Value {
    let mut entities = vec![
        entity("workflow:ci", "workflow", json!({})),
        entity("workflow:release", "workflow", json!({})),
    ];
    let mut contains = Vec::new();
    for (id, parent, data) in jobs {
        entities.push(entity(id, "job", data.clone()));
        contains.push(relationship(&format!("contains:{id}"), "contains", parent, id, json!({})));
    }
    graph(entities, contains)
}

#[test]
fn entities_group_by_kind_container_and_the_same_delta() {
    let ci = "workflow:ci";
    let names = ["job:a", "job:b", "job:c", "job:d", "job:e"];
    let before: Vec<(&str, &str, Value)> = names
        .iter()
        .map(|id| (*id, ci, json!({})))
        .chain([("job:extra", ci, json!({"matrix": true}))])
        .collect();
    let after: Vec<(&str, &str, Value)> = names
        .iter()
        .map(|id| (*id, ci, json!({"timeoutMinutes": 15})))
        .chain([("job:extra", ci, json!({"timeoutMinutes": 20}))])
        .collect();
    assert_eq!(
        groups(&workflow(&before), &workflow(&after)),
        vec![names.map(str::to_owned).to_vec()]
    );
}

#[test]
fn entities_in_other_containers_group_apart_and_one_that_moved_never_groups() {
    let (ci, release) = ("workflow:ci", "workflow:release");
    let jobs = |minutes: Value, moved: &'static str| -> Vec<(&'static str, &'static str, Value)> {
        let mut jobs: Vec<(&str, &str, Value)> = ["job:a", "job:b", "job:c", "job:d"]
            .into_iter()
            .map(|id| (id, ci, minutes.clone()))
            .collect();
        jobs.extend(
            ["job:e", "job:f", "job:g", "job:h"]
                .into_iter()
                .map(|id| (id, release, minutes.clone())),
        );
        jobs.push(("job:moved", moved, minutes));
        jobs
    };
    let found = groups(
        &workflow(&jobs(json!({"timeoutMinutes": 10}), ci)),
        &workflow(&jobs(json!({"timeoutMinutes": 15}), release)),
    );
    assert_eq!(
        found,
        vec![vec!["job:a", "job:b", "job:c", "job:d"], vec!["job:e", "job:f", "job:g", "job:h"],]
    );
}

#[test]
fn identical_additions_group_while_provenance_never_tells_them_apart() {
    let before = workflow(&[]);
    let mut after = workflow(&["job:a", "job:b", "job:c", "job:d"].map(|id| (id, "workflow:ci", json!({}))));
    let jobs = after["entities"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .filter(|entity| entity["kind"] == "job");
    for (index, entity) in jobs.enumerate() {
        entity["label"] = json!("job");
        entity["evidence"] = json!([{"kind": "source", "source": format!("ci-{index}.yml")}]);
    }
    let after = graph(
        after["entities"].as_array().unwrap().clone(),
        after["relationships"].as_array().unwrap().clone(),
    );
    let found = groups(&before, &after);
    // The four jobs, and the four `contains` relationships from their workflow.
    assert_eq!(
        found,
        vec![
            vec!["job:a", "job:b", "job:c", "job:d"],
            vec!["contains:job:a", "contains:job:b", "contains:job:c", "contains:job:d"],
        ]
    );
}

#[test]
fn added_entities_that_differ_never_group() {
    let before = workflow(&[]);
    let after = workflow(&[
        ("job:a", "workflow:ci", json!({"timeoutMinutes": 10})),
        ("job:b", "workflow:ci", json!({"timeoutMinutes": 20})),
        ("job:c", "workflow:ci", json!({"timeoutMinutes": 30})),
        ("job:d", "workflow:ci", json!({"timeoutMinutes": 40})),
    ]);
    // Each job holds something the others don't, so only their identical `contains` relationships group.
    let found = groups(&before, &after);
    assert_eq!(found, [["contains:job:a", "contains:job:b", "contains:job:c", "contains:job:d"]]);
}

#[test]
fn the_parts_of_a_split_are_items_of_their_own() {
    let mut entities = routes(4);
    entities.push(entity("middleware:auth", "middleware", json!({})));
    let before = graph(entities, Vec::new());
    let mut entities = routes(4);
    for part in ["middleware:auth-session", "middleware:auth-token"] {
        let mut split = entity(part, "middleware", json!({}));
        split["previousIds"] = json!(["middleware:auth"]);
        entities.push(split);
    }
    // Two routes call each part: four calls, but no two pairs share an end.
    let calls = vec![
        call(0, "middleware:auth-session", json!({})),
        call(1, "middleware:auth-session", json!({})),
        call(2, "middleware:auth-token", json!({})),
        call(3, "middleware:auth-token", json!({})),
    ];
    let after = graph(entities, calls);
    let comparison = compare(&before, &after, &json!({})).unwrap();
    assert!(
        comparison["changes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|change| change["correspondence"] == "split"),
        "the middleware is split"
    );
    assert_eq!(groups(&before, &after), Vec::<Vec<String>>::new());
}
