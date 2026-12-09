//! Every case of `packages/schemas/fixtures/token-estimates.json`, which the SDKs' ports run too, gets the answer the
//! fixture records.

mod common;

#[test]
fn the_shared_cases_hold() {
    let text = std::fs::read_to_string(common::fixture_path()).expect("the fixture");
    let fixture: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    let answered = common::answered_fixture(&fixture);
    for (case, answer) in fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .zip(answered["cases"].as_array().unwrap())
    {
        assert_eq!(
            case, answer,
            "{}: the crate answers differently. A shipped version never changes; for a new version's cases, run \
             `cargo run -p projections-tokens --example conformance -- --write`",
            case["id"]
        );
    }
    assert_eq!(
        text,
        common::render(&answered),
        "the fixture is written as the `conformance` example writes it"
    );
}
