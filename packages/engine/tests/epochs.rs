//! Epochs (decision 0237): what an extraction may state, and that two epochs of
//! one extractor are never compared.

use projections_engine::epochs::{MAX_EPOCH, check, explain, reextract};
use projections_engine::{Extraction, Producer};
use serde_json::{Value, json};

fn extraction(fields: Value) -> Result<Extraction, String> {
    let mut value = json!({"protocolVersion": 0, "schema": "graph/v0", "entities": [], "relationships": []});
    value.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
    Extraction::from_json(&value, "").map_err(|failure| failure[0].code.clone())
}

#[test]
fn the_side_to_extract_again_has_the_lower_epoch() {
    assert_eq!(reextract(1, 2), Some("before"));
    assert_eq!(reextract(3, 2), Some("after"));
    assert_eq!(reextract(2, 2), None);
}

#[test]
fn an_epoch_is_at_most_the_largest_safe_integer() {
    assert_eq!(MAX_EPOCH, 9_007_199_254_740_991);
    assert_eq!(extraction(json!({"epoch": 9_007_199_254_740_991u64})).unwrap().epoch(), MAX_EPOCH);
    assert_eq!(extraction(json!({"epoch": 9_007_199_254_740_992u64})).unwrap_err(), "invalid-epoch");
    assert_eq!(extraction(json!({})).unwrap().epoch(), 1);
    for written in ["2.0", "2e0", "0.2e1"] {
        let epoch: Value = serde_json::from_str(written).unwrap();
        assert_eq!(extraction(json!({"epoch": epoch})).unwrap().epoch(), 2, "{written}");
    }
    for written in ["2.5", "0.0", "-1", "9007199254740992.0"] {
        let epoch: Value = serde_json::from_str(written).unwrap();
        assert_eq!(extraction(json!({"epoch": epoch})).unwrap_err(), "invalid-epoch", "{written}");
    }
}

#[test]
fn a_producer_is_read_as_declared_within_its_limits() {
    let declared = extraction(json!({"producer": {"name": "@acme/projections-drizzle", "version": "0.15.0"}})).unwrap();
    assert_eq!(
        declared.producer(),
        Some(&Producer {
            name: "@acme/projections-drizzle".into(),
            version: "0.15.0".into()
        })
    );
    assert_eq!(extraction(json!({})).unwrap().producer(), None);
    // Characters, as JSON Schema's `maxLength` counts them, not UTF-8 bytes.
    let longest = extraction(json!({"producer": {"name": "é".repeat(256), "version": "v".repeat(128)}})).unwrap();
    assert_eq!(longest.producer().map(|producer| producer.name.chars().count()), Some(256));
    for producer in [
        json!({"name": "n".repeat(257), "version": "1"}),
        json!({"name": "n", "version": "v".repeat(129)}),
    ] {
        assert_eq!(extraction(json!({"producer": producer})).unwrap_err(), "invalid-producer");
    }
}

#[test]
fn two_epochs_are_refused_naming_the_side_to_extract_again() {
    let (one, two) = (extraction(json!({})).unwrap(), extraction(json!({"epoch": 2})).unwrap());
    assert!(check(&two, &extraction(json!({"epoch": 2})).unwrap()).is_ok());
    let failure = check(&one, &two).unwrap_err();
    assert_eq!(
        (failure[0].code.as_str(), failure[0].path.as_str()),
        ("epoch-mismatch", "/after/epoch")
    );
    assert!(failure[0].message.contains("(1 and 2)") && failure[0].message.contains("extract the before side again"));
    assert_eq!(explain(2, 2), None);
    assert!(check(&two, &one).unwrap_err()[0].message.contains("extract the after side again"));
}
