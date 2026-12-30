use super::super::relations;
use super::{CATALOG, IDS, RELATION_FORBIDDEN, RELATION_NOT_ALLOWED, english};
use projections_engine::message_args;
use projections_engine::messages::Message;
use serde_json::{Map, Value};
use std::collections::BTreeSet;

/// Sample arguments for each message, with the English the comparator writes for them.
const SAMPLES: &str = include_str!("../../../../tests/fixtures/messages.json");

fn catalog() -> Map<String, Value> {
    serde_json::from_str(CATALOG).expect("the catalog is a JSON object")
}

#[test]
fn the_catalog_holds_every_id_the_comparator_emits_and_no_other() {
    let ids: BTreeSet<String> = catalog().keys().cloned().collect();
    let emitted: BTreeSet<String> = IDS.iter().map(|id| (*id).to_owned()).collect();
    assert_eq!(ids, emitted);
    assert!(ids.iter().all(|id| id.starts_with("rules.")), "{ids:?}");
}

#[test]
fn each_message_formats_its_samples_as_the_comparator_writes_them() {
    let samples: Value = serde_json::from_str(SAMPLES).unwrap();
    let mut sampled = BTreeSet::new();
    for case in samples["cases"].as_array().unwrap() {
        let id = IDS.iter().find(|id| case["id"] == **id).expect("a sample's ID is emitted");
        sampled.insert(*id);
        let message = Message {
            id,
            args: message_args(&case["args"]).unwrap(),
        };
        assert_eq!(english(&message).unwrap(), case["english"], "{id}");
    }
    assert_eq!(sampled, IDS.into_iter().collect(), "every message has a sample");
}

#[test]
fn an_identifier_with_backticks_is_still_one_code_span() {
    let message = Message::new(super::SELF_RELATION).arg("entity", "a`b\\c").arg("rule", "r");
    assert_eq!(english(&message).unwrap(), "``a`b\\c`` relates to itself (r).");
}

#[test]
fn the_relation_messages_word_each_kind_the_table_knows_and_no_other() {
    let kinds: BTreeSet<&str> = relations::kinds().collect();
    for id in [RELATION_FORBIDDEN, RELATION_NOT_ALLOWED] {
        for kind in &kinds {
            let message = Message::new(id)
                .arg("source", "a")
                .arg("target", "b")
                .arg("kind", *kind)
                .arg("kinds", vec![*kind])
                .arg("rule", "r")
                .arg("description", "Why.");
            assert!(!english(&message).unwrap().contains("is related to"), "{id} words `{kind}`");
        }
        let source = catalog()[id].as_str().unwrap().to_owned();
        let keys: BTreeSet<&str> = source
            .lines()
            .filter(|line| line.contains("{{"))
            .filter_map(|line| line.split(' ').next())
            .filter(|key| *key != "*")
            .collect();
        assert_eq!(keys, kinds, "{id}'s variants");
    }
}
