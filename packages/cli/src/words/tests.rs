use super::{CATALOG, catalog, english};
use projections_engine::message_args;
use projections_engine::messages::Message;
use serde_json::Value;
use std::collections::BTreeSet;

/// Sample arguments for each message, with the English the CLI writes for them.
const SAMPLES: &str = include_str!("../../tests/fixtures/messages.json");

/// Every ID the CLI emits: its limitations' and its notices'.
fn emitted() -> BTreeSet<&'static str> {
    crate::limitation::IDS.into_iter().chain(crate::notice::IDS).collect()
}

#[test]
fn the_catalog_holds_every_id_the_cli_emits_and_only_those() {
    let ids: BTreeSet<&str> = catalog().ids().collect();
    assert_eq!(ids, emitted(), "every message is one the CLI emits");
    assert!(ids.iter().all(|id| id.starts_with("cli.")), "{ids:?}");
    let source: serde_json::Map<String, Value> = serde_json::from_str(CATALOG).unwrap();
    assert_eq!(source.len(), ids.len());
}

#[test]
fn each_message_formats_its_samples_as_the_cli_writes_them() {
    let samples: Value = serde_json::from_str(SAMPLES).unwrap();
    let emitted = emitted();
    let mut sampled = BTreeSet::new();
    for case in samples["cases"].as_array().unwrap() {
        let id = *emitted.iter().find(|id| case["id"] == **id).expect("a sample's ID is the CLI's");
        sampled.insert(id);
        let message = Message {
            id,
            args: message_args(&case["args"]).unwrap(),
        };
        assert_eq!(english(&message), case["english"], "{id} {}", case["args"]);
    }
    assert_eq!(sampled, emitted, "every message has a sample");
}
