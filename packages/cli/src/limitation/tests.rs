use super::{CATALOG, Changed, Exceeded, IDS, InPlace, Limitation, catalog, english, recorded};
use projections_engine::message_args;
use projections_engine::messages::Message;
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Sample arguments for each message, with the English the CLI writes for them.
const SAMPLES: &str = include_str!("../../tests/fixtures/messages.json");

#[test]
fn the_catalog_holds_every_id_the_cli_emits_and_only_those() {
    let ids: BTreeSet<&str> = catalog().ids().collect();
    assert_eq!(ids, IDS.into_iter().collect(), "every message is one the CLI emits");
    assert!(ids.iter().all(|id| id.starts_with("cli.")), "{ids:?}");
    let source: serde_json::Map<String, Value> = serde_json::from_str(CATALOG).unwrap();
    assert_eq!(source.len(), ids.len());
}

#[test]
fn each_message_formats_its_samples_as_the_cli_writes_them() {
    let samples: Value = serde_json::from_str(SAMPLES).unwrap();
    let mut sampled = BTreeSet::new();
    for case in samples["cases"].as_array().unwrap() {
        let id = IDS.into_iter().find(|id| case["id"] == *id).expect("a sample's ID is the CLI's");
        sampled.insert(id);
        let message = Message {
            id,
            args: message_args(&case["args"]).unwrap(),
        };
        assert_eq!(english(&message), case["english"], "{id} {}", case["args"]);
    }
    assert_eq!(sampled, IDS.into_iter().collect(), "every message has a sample");
}

/// `limitation`'s English and its words, as a saved extraction records them.
fn said(limitation: &Limitation) -> (String, Value) {
    let entry = limitation.entry();
    assert_eq!(entry["message"], limitation.english());
    (limitation.english().to_owned(), entry["words"].clone())
}

#[test]
fn a_limitation_names_a_few_then_counts_the_rest_in_its_words_too() {
    let paths: Vec<String> = (0..12).map(|index| format!("p{index}")).collect();
    let (english, words) = said(&super::unwritable_paths(&paths, 10));
    assert!(english.starts_with("12 paths' names can't be written"), "{english}");
    assert!(
        english.ends_with(": p0, p1, p2, p3, p4, p5, p6, p7, p8, p9 and 2 more."),
        "{english}"
    );
    assert_eq!(
        words,
        json!([{"id": "cli.unwritable-paths", "args": {"count": 12, "paths": &paths[..10], "more": 2}}])
    );
    let (english, words) = said(&super::unwritable_paths(&paths[..1], 10));
    assert_eq!(
        english,
        "1 path's name can't be written on this platform, so it was skipped and extractors did not see it: p0."
    );
    assert_eq!(words[0]["args"], json!({"count": 1, "paths": ["p0"], "more": 0}));
}

#[test]
fn closed_sets_are_arguments_a_message_selects_on() {
    let (english, words) = said(&super::in_place(InPlace::Clean));
    assert!(english.starts_with("Extracted in place in a clean checkout"), "{english}");
    assert_eq!(words, json!([{"id": "cli.in-place", "args": {"checkout": "clean"}}]));
    let (_, words) = said(&super::changed_while_running(Changed::BuildOutputs));
    assert_eq!(words[0]["args"], json!({"changed": "build-outputs"}));
    let (english, words) = said(&super::too_large_to_copy(Exceeded::Bytes(1_500_000), &["src".to_owned()], 20));
    assert!(english.contains("(1500000 bytes)"), "{english}");
    assert_eq!(words[0]["args"]["over"], "bytes");
}

#[test]
fn someone_else_s_words_are_an_argument() {
    let (english, words) = said(&super::extractor_warned("a.sql: skipped {x}".to_owned()));
    assert_eq!(english, "The extractor warned: a.sql: skipped {x}");
    assert_eq!(
        words,
        json!([{"id": "cli.extractor-warned", "args": {"warning": "a.sql: skipped {x}"}}])
    );
}

#[test]
fn provenance_records_each_limitation_as_english_and_as_an_entry_in_order() {
    let limitations = [super::isolation(false), super::supplied_output("raw.json")];
    let (english, entries) = recorded(&limitations);
    assert_eq!(english, json!([limitations[0].english(), limitations[1].english()]));
    assert_eq!(entries[1]["message"], limitations[1].english());
    assert_eq!(
        entries[1]["words"],
        json!([{"id": "cli.supplied-output", "args": {"file": "raw.json"}}])
    );
}

#[test]
fn supplied_output_is_read_from_words_and_from_an_older_document_s_english() {
    let supplied = super::supplied_output("raw.json");
    let (english, entries) = recorded(std::slice::from_ref(&supplied));
    let current = json!({"limitations": english, "limitationEntries": entries});
    assert_eq!(super::supplied_output_of(&current), Some(supplied.english()));
    // Entries say it by its ID alone: English that merely starts the same way doesn't.
    let worded_otherwise = json!({"limitations": [supplied.english()], "limitationEntries": [{"message": supplied.english()}]});
    assert_eq!(super::supplied_output_of(&worded_otherwise), None);
    // Any of an entry's messages may say it, not only its first.
    let (_, mut second) = recorded(std::slice::from_ref(&supplied));
    second[0]["words"]
        .as_array_mut()
        .unwrap()
        .insert(0, json!({"id": "cli.other", "args": {}}));
    assert_eq!(
        super::supplied_output_of(&json!({"limitationEntries": second})),
        Some(supplied.english())
    );
    let older = json!({"limitations": ["Local execution is not a sandbox.", supplied.english()]});
    assert_eq!(super::supplied_output_of(&older), Some(supplied.english()));
    assert_eq!(
        super::supplied_output_of(&json!({"limitations": ["Local execution is not a sandbox."]})),
        None
    );
}

#[test]
fn a_saved_extraction_reads_with_its_limitations_as_entries_alone_but_not_with_neither() {
    let extraction = json!({"protocolVersion": 0, "schema": "graph/v0", "entities": [], "relationships": []});
    let normalized = crate::engine("normalize", json!({"extraction": extraction})).unwrap();
    let digest = crate::engine("canonicalize", json!({"extraction": normalized})).unwrap()["digest"].clone();
    let document = |limitations: Value| {
        let mut provenance = json!({
            "revision": {"kind": "commit", "ref": "a".repeat(40), "commit": "a".repeat(40), "dirty": false},
            "extractor": {"id": "executable", "version": "1"},
            "definition": {"id": "services", "title": "Services", "renderer": "graph", "extractor": {"command": ["python3", "extract.py"]}},
            "definitionDigest": format!("sha256:{}", "d".repeat(64)),
            "reproducibility": "local",
        });
        provenance.as_object_mut().unwrap().extend(limitations.as_object().unwrap().clone());
        json!({"format": "projections.extraction", "version": 0, "projection": {"id": "services", "title": "Services", "renderer": "graph"},
            "extraction": extraction, "provenance": provenance, "digest": digest})
    };
    // As writers will write it once they stop writing the strings (docs/maintainers/schema-publishing.md#replacing-a-field): kept as it is.
    let entries = json!({"limitationEntries": [{"message": "External toolchains are not installed or pinned automatically."}]});
    let read = crate::artifact::validate_extraction(&document(entries.clone())).unwrap();
    assert_eq!(read["provenance"]["limitationEntries"], entries["limitationEntries"]);
    assert!(read["provenance"].get("limitations").is_none(), "{read}");
    assert!(crate::artifact::validate_extraction(&document(json!({}))).is_err());
    // With both forms, they say the same limitations in the same order.
    let both = json!({"limitations": ["A.", "B."], "limitationEntries": [{"message": "A."}, {"message": "B."}]});
    assert!(crate::artifact::validate_extraction(&document(both)).is_ok());
    for differing in [
        json!({"limitations": ["A.", "B."], "limitationEntries": [{"message": "B."}, {"message": "A."}]}),
        json!({"limitations": ["A.", "B."], "limitationEntries": [{"message": "A."}]}),
        json!({"limitations": ["A."], "limitationEntries": [{"message": "A."}, {"message": "B."}]}),
    ] {
        assert!(
            crate::artifact::validate_extraction(&document(differing.clone())).is_err(),
            "{differing}"
        );
    }
}
