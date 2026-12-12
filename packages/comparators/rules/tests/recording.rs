//! Recording round-trips: for generated rules files, extractions and renames,
//! enforcing what `projections enforce --record` writes finds no stale, loose
//! or moved exception, excepts every violation but those recording left to a
//! person, and recording again changes nothing.

use projections_comparator_rules::structural::recording::{Recording, record};
use projections_comparator_rules::structural::{Completeness, Options, Recorded, Rules};
use proptest::prelude::*;
use proptest::sample::subsequence;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Entities in the extraction.
const N: usize = 4;
/// IDs an exception may name: each entity's current ID, the ID it may have
/// been renamed from, and one no entity has.
const POOL: usize = 2 * N + 1;
const CAPABILITIES: [&str; 3] = ["fs", "net", "env"];
const VERSIONS: [&str; 3] = ["1", "2", "3"];

fn current(index: usize) -> String {
    match index {
        // One ID YAML must quote, escaping a quote in it, which sorts between `old:*` and `p:*`, so renaming an
        // `old:*` cycle member beside it reorders the two.
        1 => "om'1".into(),
        // And one YAML must quote that sorts before every other.
        index if index == N - 1 => format!("@scope/p{index}"),
        index => format!("p:{index}"),
    }
}

fn pooled(index: usize) -> String {
    match index {
        index if index < N => current(index),
        index if index < 2 * N => format!("old:{}", index - N),
        _ => "gone".into(),
    }
}

fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

#[derive(Clone, Debug)]
struct Item {
    renamed: bool,
    capabilities: Vec<&'static str>,
    version: &'static str,
    ok: bool,
    /// Its `layers` row: the entities it may depend on, or none.
    row: Option<Vec<usize>>,
}

fn item() -> impl Strategy<Value = Item> {
    (
        any::<bool>(),
        subsequence(CAPABILITIES.to_vec(), 0..=3),
        prop::sample::select(VERSIONS.to_vec()),
        prop::bool::weighted(0.6),
        prop::option::weighted(0.8, subsequence((0..N).collect::<Vec<_>>(), 0..=N)),
    )
        .prop_map(|(renamed, capabilities, version, ok, row)| Item {
            renamed,
            capabilities,
            version,
            ok,
            row,
        })
}

/// What one rule's exceptions say of one subject (`from` or entity).
#[derive(Clone, Debug)]
enum Entries {
    None,
    /// Exact entries: each a target (a pool index, or for `values` a capability) and whether it has a `via`.
    Exact(Vec<(usize, bool)>),
    /// A budget, and whether it has a `via`.
    Budget(usize, bool),
}

fn entries(targets: usize) -> impl Strategy<Value = Entries> {
    prop_oneof![
        3 => Just(Entries::None),
        2 => prop::collection::btree_map(0..targets, prop::bool::weighted(0.2), 1..=3)
            .prop_map(|exact| Entries::Exact(exact.into_iter().collect())),
        1 => (1usize..=3, prop::bool::weighted(0.2)).prop_map(|(max, via)| Entries::Budget(max, via)),
    ]
}

#[derive(Clone, Debug)]
struct Case {
    items: Vec<Item>,
    /// Each ordered pair's relationship: none, `depends` or `bundles`.
    relationships: Vec<u8>,
    never: Vec<Entries>,
    /// `only`'s entries, each subject also with a missing-row entry when no budget.
    only: Vec<(Entries, bool)>,
    values: Vec<Entries>,
    must: Vec<bool>,
    same_value: Vec<Vec<&'static str>>,
    cycles: Vec<Vec<usize>>,
    /// Entries for the extraction's own cycles: which, and for each member whether to name it by its old ID.
    real_cycles: Vec<(usize, Vec<bool>)>,
    /// Whether the file records the extractor already.
    recorded: bool,
    /// Whether entries are written as flow mappings.
    flow: bool,
}

fn case() -> impl Strategy<Value = Case> {
    (
        prop::collection::vec(item(), N),
        prop::collection::vec(prop_oneof![3 => Just(0u8), 2 => Just(1u8), 1 => Just(2u8)], N * N),
        prop::collection::vec(entries(POOL), POOL),
        prop::collection::vec((entries(POOL), prop::bool::weighted(0.3)), POOL),
        prop::collection::vec(entries(CAPABILITIES.len()), POOL),
        prop::collection::vec(prop::bool::weighted(0.3), POOL),
        prop::collection::btree_set(subsequence(VERSIONS.to_vec(), 1..=3), 0..=2),
        prop::collection::btree_set(prop::collection::btree_set(0..POOL, 1..=3), 0..=2),
        prop::collection::vec((0..N, prop::collection::vec(prop::bool::weighted(0.7), N)), 0..=2),
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(
            |(items, relationships, never, only, values, must, same_value, cycles, real_cycles, recorded, flow)| Case {
                items,
                relationships,
                never,
                only,
                values,
                must,
                same_value: same_value.into_iter().collect(),
                cycles: cycles.into_iter().map(|members| members.into_iter().collect()).collect(),
                real_cycles,
                recorded,
                flow,
            },
        )
}

fn extraction(case: &Case) -> Value {
    let entities: Vec<Value> = case
        .items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let mut entity = json!({
                "id": current(index),
                "kind": "package",
                "label": current(index),
                "data": {"path": format!("dir{index}"), "capabilities": item.capabilities, "version": item.version, "ok": item.ok},
            });
            if item.renamed {
                entity["previousIds"] = json!([pooled(N + index)]);
            }
            entity
        })
        .collect();
    let mut relationships = Vec::new();
    for (pair, kind) in case.relationships.iter().enumerate() {
        let kind = match kind {
            1 => "depends",
            2 => "bundles",
            _ => continue,
        };
        let (from, to) = (current(pair / N), current(pair % N));
        relationships.push(json!({"id": format!("{kind}:{from}->{to}"), "kind": kind, "from": from, "to": to}));
    }
    json!({"protocolVersion": 0, "schema": "graph/v0", "entities": entities, "relationships": relationships})
}

/// An entry's lines: its keys, then its reason.
fn entry(flow: bool, keys: &[(&str, String)]) -> String {
    let mut keys = keys.to_vec();
    keys.push(("reason", "Generated.".into()));
    if flow {
        let fields: Vec<String> = keys.iter().map(|(key, value)| format!("{key}: {value}")).collect();
        return format!("      - {{{}}}\n", fields.join(", "));
    }
    keys.iter()
        .enumerate()
        .map(|(index, (key, value))| format!("      {} {key}: {value}\n", if index == 0 { "-" } else { " " }))
        .collect()
}

fn exceptions(entries: &[String]) -> String {
    if entries.is_empty() {
        String::new()
    } else {
        format!("    exceptions:\n{}", entries.concat())
    }
}

/// The entries of a rule keyed by `from` (`key` is `from`) or entity (`entity`, with `field`).
fn keyed<'a>(
    case: &Case,
    subjects: impl IntoIterator<Item = &'a Entries>,
    key: &str,
    value: &dyn Fn(usize) -> (&'static str, String),
) -> Vec<String> {
    let via = |via: bool| via.then(|| ("via", "{kind: bundles}".to_owned()));
    let field = (key == "entity").then(|| ("field", "data.capabilities".to_owned()));
    let mut out = Vec::new();
    for (subject, entries) in subjects.into_iter().enumerate() {
        let head = (key, quoted(&pooled(subject)));
        match entries {
            Entries::None => {}
            Entries::Exact(targets) => {
                for &(target, has_via) in targets {
                    let keys: Vec<(&str, String)> = [Some(head.clone()), field.clone(), Some(value(target))]
                        .into_iter()
                        .chain([if key == "from" { via(has_via) } else { None }])
                        .flatten()
                        .collect();
                    out.push(entry(case.flow, &keys));
                }
            }
            Entries::Budget(max, has_via) => {
                let keys: Vec<(&str, String)> = [Some(head), field.clone(), Some(("max", max.to_string()))]
                    .into_iter()
                    .chain([if key == "from" { via(*has_via) } else { None }])
                    .flatten()
                    .collect();
                out.push(entry(case.flow, &keys));
            }
        }
    }
    out
}

/// The extraction's cycles over `depends`: each strongly connected component of more than one entity, or an entity
/// that depends on itself, as entity indexes.
fn components(case: &Case) -> Vec<Vec<usize>> {
    let mut reach: Vec<Vec<bool>> = (0..N)
        .map(|from| (0..N).map(|to| case.relationships[from * N + to] == 1).collect())
        .collect();
    for via in 0..N {
        for from in 0..N {
            for to in 0..N {
                reach[from][to] = reach[from][to] || (reach[from][via] && reach[via][to]);
            }
        }
    }
    let mut found: Vec<Vec<usize>> = Vec::new();
    for member in (0..N).filter(|&member| reach[member][member]) {
        let component: Vec<usize> = (0..N).filter(|&other| reach[member][other] && reach[other][member]).collect();
        if !found.contains(&component) {
            found.push(component);
        }
    }
    found
}

fn rules(case: &Case) -> String {
    let to = |target: usize| ("to", quoted(&pooled(target)));
    let mut text = String::from("format: projections.rules\nversion: 0\n");
    if case.recorded {
        text.push_str("recorded-with: {extractor: generated, version: '1'}\n");
    }
    let rows: Vec<String> = case
        .items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| {
            let allowed: Vec<String> = item.row.as_ref()?.iter().map(|target| format!("dir{target}")).collect();
            Some(format!("{{key: dir{index}, allowed: [{}]}}", allowed.join(", ")))
        })
        .collect();
    text.push_str(&format!(
        "tables:\n  layers:\n    description: Who may depend on whom.\n    key: data.path\n    columns: [allowed]\n    rows: [{}]\n",
        rows.join(", ")
    ));
    text.push_str("rules:\n");
    let rule = |id: &str, body: &str, entries: Vec<String>| {
        format!(
            "  - id: {id}\n    description: Generated.\n    enforcement: required\n    {body}\n{}",
            exceptions(&entries)
        )
    };
    text.push_str(&rule(
        "never",
        "never: {select: {from: {kind: package}}, reach: direct}",
        keyed(case, &case.never, "from", &to),
    ));
    let mut only = keyed(case, case.only.iter().map(|(entries, _)| entries), "from", &to);
    // A missing row's exact entry, `from` alone, on a subject without a budget.
    for (subject, (entries, missing)) in case.only.iter().enumerate() {
        if *missing && !matches!(entries, Entries::Budget(..)) {
            only.push(entry(case.flow, &[("from", quoted(&pooled(subject)))]));
        }
    }
    text.push_str(&rule(
        "only",
        "only: {scope: {from: {kind: package}}, allow: [{to: {table: layers, columns: [allowed], missing: violation}}]}",
        only,
    ));
    text.push_str(&rule(
        "values",
        "values: {select: {kind: package}, field: data.capabilities, none-of: [fs, net]}",
        keyed(case, &case.values, "entity", &|capability| {
            ("value", CAPABILITIES[capability].to_owned())
        }),
    ));
    let must: Vec<String> = case
        .must
        .iter()
        .enumerate()
        .filter(|(_, listed)| **listed)
        .map(|(subject, _)| entry(case.flow, &[("entity", quoted(&pooled(subject)))]))
        .collect();
    text.push_str(&rule(
        "must",
        "must: {select: {kind: package}, expression: item.data.ok, message: \"'not ok'\"}",
        must,
    ));
    let same: Vec<String> = case
        .same_value
        .iter()
        .map(|values| {
            let values: Vec<String> = values.iter().map(|value| quoted(value)).collect();
            entry(
                case.flow,
                &[("field", "data.version".into()), ("value", format!("[{}]", values.join(", ")))],
            )
        })
        .collect();
    text.push_str(&rule(
        "same-value",
        "same-value: {select: {kind: package}, field: data.version}",
        same,
    ));
    // Each entry names a distinct set of members, as the reader requires.
    let mut named: Vec<Vec<String>> = case
        .cycles
        .iter()
        .map(|members| members.iter().map(|&member| pooled(member)).collect())
        .collect();
    let components = components(case);
    for (which, old) in &case.real_cycles {
        if components.is_empty() {
            break;
        }
        let members = components[which % components.len()]
            .iter()
            .map(|&member| {
                pooled(if old[member] && case.items[member].renamed {
                    N + member
                } else {
                    member
                })
            })
            .collect();
        named.push(members);
    }
    let mut seen = BTreeSet::new();
    named.retain(|members| seen.insert(members.iter().cloned().collect::<BTreeSet<_>>()));
    let cycles: Vec<String> = named
        .iter()
        .map(|members| {
            let members: Vec<String> = members.iter().map(|member| quoted(member)).collect();
            entry(case.flow, &[("members", format!("[{}]", members.join(", ")))])
        })
        .collect();
    text.push_str(&rule("no-cycles", "no-cycles: {select: {via: {kind: depends}}}", cycles));
    text
}

fn extractor() -> Recorded {
    Recorded {
        extractor: "generated".into(),
        version: "1".into(),
    }
}

fn enforce(text: &str, extraction: &Value) -> Result<Value, String> {
    let rules = Rules::from_yaml(text).map_err(|failure| format!("{failure:?}\n{text}"))?;
    let options = Options {
        canonical_inputs: true,
        extractor: Some(extractor()),
        ..Options::default()
    };
    rules
        .enforce(extraction, Completeness::default(), options)
        .map_err(|failure| format!("{failure:?}"))
}

fn recorded(text: &str, extraction: &Value, add: bool) -> Result<Recording, TestCaseError> {
    record(text, extraction, Completeness::default(), Some(&extractor()), add)
        .map_err(|(_, failure)| TestCaseError::fail(format!("Recording failed: {failure:?}\n{text}")))
}

/// Each rejected violation, as `(rule, message, why)`.
fn rejected(verification: &Value) -> BTreeSet<(String, String, String)> {
    let mut found = BTreeSet::new();
    for result in verification["results"].as_array().unwrap() {
        for violation in result["violations"].as_array().unwrap() {
            if let Some(rejected) = violation.get("rejectedBy") {
                found.insert((
                    result["rule"].as_str().unwrap().to_owned(),
                    violation["message"].as_str().unwrap().to_owned(),
                    rejected["why"].as_str().unwrap().to_owned(),
                ));
            }
        }
    }
    found
}

fn undecided(recording: &Recording) -> BTreeSet<(String, String, String)> {
    recording
        .undecided
        .iter()
        .map(|undecided| (undecided.rule.clone(), undecided.message.clone(), undecided.why.clone()))
        .collect()
}

/// Every exception holds: none stale, loose or moved; with `add`, every violation excepted or rejected.
fn holds(verification: &Value, add: bool, text: &str) -> Result<(), TestCaseError> {
    prop_assert_eq!(verification["exceptions"]["current"].clone(), json!(true));
    for result in verification["results"].as_array().unwrap() {
        prop_assert_ne!(result["outcome"].clone(), json!("error"), "{}", result);
        for key in ["staleExceptions", "looseExceptions", "movedExceptions"] {
            prop_assert_eq!(result[key].clone(), json!([]), "{} in {}\n{}", key, result, text);
        }
        if add {
            for violation in result["violations"].as_array().unwrap() {
                prop_assert!(
                    violation.get("exception").is_some() || violation.get("rejectedBy").is_some(),
                    "unexcepted {} in {}\n{}",
                    violation,
                    result["rule"],
                    text
                );
            }
        }
    }
    Ok(())
}

fn round_trip(case: &Case) -> Result<(), TestCaseError> {
    let text = rules(case);
    let extraction = extraction(case);
    let before = enforce(&text, &extraction).map_err(TestCaseError::fail)?;
    for add in [false, true] {
        let recording = recorded(&text, &extraction, add)?;
        // A person writes each added entry's reason.
        let written = recording.text.replace("reason: ''", "reason: Recorded.");
        prop_assert_eq!(written.matches("reason: Recorded.").count(), recording.added);
        // An existing `recorded-with` is kept current; a file without one gains it only when recording writes IDs.
        let wrote_ids = recording.added > 0 || recording.moved > 0;
        let expected = usize::from(case.recorded || wrote_ids);
        prop_assert_eq!(
            written.matches("recorded-with: {extractor: generated, version: '1'}\n").count(),
            expected
        );
        let after = enforce(&written, &extraction).map_err(TestCaseError::fail)?;
        holds(&after, add, &written)?;
        // What recording left to a person is what enforcing then rejects, and includes what was rejected before.
        prop_assert_eq!(undecided(&recording), rejected(&after), "{}", written);
        prop_assert!(rejected(&before).is_subset(&undecided(&recording)));
        // Recording again, against the identity version now recorded, changes nothing.
        let again = recorded(&written, &extraction, add)?;
        prop_assert_eq!(&again.text, &written);
        prop_assert_eq!((again.removed, again.moved, again.lowered, again.added), (0, 0, 0, 0));
        prop_assert_eq!(undecided(&again), undecided(&recording));
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn enforcing_what_recording_writes_holds(case in case()) {
        round_trip(&case)?;
    }
}

/// The generator reaches every shape recording handles.
#[test]
fn the_generated_cases_reach_every_exception_shape() {
    use proptest::strategy::ValueTree;
    use proptest::test_runner::TestRunner;
    let mut runner = TestRunner::deterministic();
    let (mut moved, mut lowered, mut added, mut removed, mut undecided) = (0, 0, 0, 0, 0);
    let mut excepted: BTreeSet<String> = BTreeSet::new();
    let mut moves: BTreeSet<String> = BTreeSet::new();
    for _ in 0..512 {
        let case = case().new_tree(&mut runner).unwrap().current();
        let (text, extraction) = (rules(&case), extraction(&case));
        let Ok(recording) = record(&text, &extraction, Completeness::default(), Some(&extractor()), true) else {
            continue;
        };
        let parsed = projections_comparator_rules::parse(&text).unwrap();
        for result in enforce(&text, &extraction).unwrap()["results"].as_array().unwrap() {
            for moved in result["movedExceptions"].as_array().unwrap() {
                let entry = parsed.pointer(moved["exception"].as_str().unwrap()).unwrap().as_object().unwrap();
                let shape: Vec<&str> = entry.keys().map(String::as_str).filter(|key| *key != "reason").collect();
                moves.insert(format!("{} {}", result["rule"].as_str().unwrap(), shape.join(",")));
            }
        }
        (moved, lowered, added, removed) = (
            moved + recording.moved,
            lowered + recording.lowered,
            added + recording.added,
            removed + recording.removed,
        );
        undecided += recording.undecided.len();
        let written = recording.text.replace("reason: ''", "reason: Recorded.");
        let Ok(after) = enforce(&written, &extraction) else { continue };
        for result in after["results"].as_array().unwrap() {
            for violation in result["violations"].as_array().unwrap() {
                if violation.get("exception").is_some() {
                    let shape: Vec<&str> = ["from", "to", "entity", "value", "members"]
                        .into_iter()
                        .filter(|key| violation.get(*key).is_some())
                        .collect();
                    excepted.insert(format!("{} {}", result["rule"].as_str().unwrap(), shape.join(",")));
                }
            }
        }
    }
    assert!(moved > 0 && lowered > 0 && added > 0 && removed > 0 && undecided > 0);
    let expected = [
        "must entity",
        "never from,to",
        "no-cycles members",
        "only from",
        "only from,to",
        "same-value value",
        "values entity,value",
    ];
    assert_eq!(excepted, expected.into_iter().map(str::to_owned).collect(), "{excepted:?}");
    for shape in [
        "never from,to",
        "never from,max",
        "never from,to,via",
        "only from",
        "only from,to",
        "only from,max",
        "values entity,field,value",
        "values entity,field,max",
        "must entity",
        "no-cycles members",
    ] {
        assert!(moves.contains(shape), "no case moves `{shape}`: {moves:?}");
    }
}
