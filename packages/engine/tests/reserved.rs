//! Reserved forms an extraction doesn't declare: the Engine escapes them as a
//! writer would, and what the extractor wrote about its data (volatile paths,
//! spreads, generated values' bases, the digest) still means what it did.

use projections_engine::volatility::{basis_digest, generated_values, vary};
use projections_engine::{canonicalize, normalize};
use serde_json::{Value, json};

fn extraction(data: Value, volatile: Value) -> Value {
    json!({"protocolVersion": 0, "schema": "graph/v0", "entities": [{"id": "a", "kind": "test", "label": "a", "data": data}],
        "relationships": [], "volatile": volatile})
}

fn digest(extraction: &Value) -> String {
    canonicalize(&normalize(extraction, "").unwrap()).unwrap().1
}

#[test]
fn escaping_only_metadata_leaves_the_digest_as_it_was() {
    let plain = json!({"protocolVersion": 0, "schema": "graph/v0", "entities": [], "relationships": []});
    let mut noted = plain.clone();
    noted["metadata"] = json!({"note": {"exactNumber": "literal"}});
    let normalized = normalize(&noted, "").unwrap();
    assert_eq!(normalized["metadata"], json!({"note": {"~exactNumber": "literal"}}));
    assert_eq!(normalized["reservedForms"], json!(["exactNumber"]));
    assert_eq!(digest(&noted), digest(&plain));
}

#[test]
fn a_volatile_path_and_spread_through_an_escaped_key_still_resolve() {
    let volatile = json!([{"path": "/data/value/exactNumber", "tolerance": {"spread": "/data/spread/exactNumber", "factor": 2}}]);
    let run = |value: f64| {
        extraction(
            json!({"value": {"exactNumber": value}, "spread": {"exactNumber": 10}}),
            volatile.clone(),
        )
    };
    let normalized = normalize(&run(100.0), "").unwrap();
    assert_eq!(normalized["entities"][0]["data"]["value"], json!({"~exactNumber": 100.0}));
    let variation = vary(&run(100.0), &run(120.0)).unwrap();
    assert!(!variation.equal);
    assert_eq!(variation.within.len(), 1, "{variation:?}");
    assert!(variation.beyond.is_empty(), "{variation:?}");
    let variation = vary(&run(100.0), &run(200.0)).unwrap();
    assert_eq!(variation.beyond.len(), 1, "{variation:?}");
}

#[test]
fn a_basis_with_one_part_named_like_a_reserved_form_is_still_a_basis_with_its_digest() {
    let declaration = json!([{"path": "/data/summary", "generated": true, "basis": "/data/summaryBasis"}]);
    let basis = json!({"exactNumber": "sha256:x"});
    let written = extraction(json!({"summary": "Sums", "summaryBasis": basis}), declaration);
    let normalized = normalize(&written, "").unwrap();
    assert_eq!(
        normalized["entities"][0]["data"]["summaryBasis"],
        json!({"~exactNumber": "sha256:x"})
    );
    // Read again, it is the same, and its digest is the one the extractor computed for the basis it wrote.
    assert_eq!(normalize(&normalized, "").unwrap(), normalized);
    let generated = generated_values(&normalized);
    assert_eq!(generated.len(), 1);
    assert_eq!(generated[0].basis, basis_digest(&basis).unwrap());
}

#[test]
fn data_itself_is_never_escaped_so_its_own_tilde_key_is_its_own() {
    let volatile = json!([{"path": "/data/exactNumber", "tolerance": {"absolute": 50}}]);
    let run = |value: i64| extraction(json!({"~exactNumber": value}), volatile.clone());
    let variation = vary(&run(100), &run(110)).unwrap();
    assert!(variation.within.is_empty(), "{variation:?}");
    assert_eq!(variation.beyond.len(), 1, "{variation:?}");
}

#[test]
fn a_wildcard_binds_the_name_the_extractor_wrote_where_only_the_basis_map_is_escaped() {
    let declaration = json!([{"path": "/data/items/*/summary", "generated": true, "basis": "/data/bases/*"}]);
    let run = |input: &str| {
        extraction(
            json!({"items": {"exactNumber": {"summary": "Sums"}, "note": "n"}, "bases": {"exactNumber": {"input": input}}}),
            declaration.clone(),
        )
    };
    let normalized = normalize(&run("a"), "").unwrap();
    assert_eq!(normalized["entities"][0]["data"]["bases"], json!({"~exactNumber": {"input": "a"}}));
    assert_eq!(
        generated_values(&normalized)[0].basis,
        basis_digest(&json!({"input": "a"})).unwrap()
    );
    let variation = vary(&run("a"), &run("b")).unwrap();
    assert_eq!(variation.beyond.len(), 1, "{variation:?}");
    assert_eq!(variation.beyond[0].because, ["input"], "{variation:?}");
}

#[test]
fn a_changed_basis_part_named_like_a_reserved_form_is_said_by_its_own_name() {
    let declaration = json!([{"path": "/data/summary", "generated": true, "basis": "/data/summaryBasis"}]);
    let run = |part: &str| {
        extraction(
            json!({"summary": "Sums", "summaryBasis": {"exactNumber": part}}),
            declaration.clone(),
        )
    };
    let variation = vary(&run("sha256:a"), &run("sha256:b")).unwrap();
    assert_eq!(variation.beyond.len(), 1, "{variation:?}");
    assert_eq!(variation.beyond[0].because, ["exactNumber"], "{variation:?}");
}
