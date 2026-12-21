//! The factories work as their inputs do: a stage made by hand rejects what the definition's inputs reject.

use projections_extractor_sdk::testing;
use projections_extractor_swift_api::{Graphs, Pipeline, declarations, extract, graphs_stage, options};
use serde_json::json;

#[test]
fn the_graphs_stage_rejects_what_the_inputs_reject() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "api", "extractor": "swift-public-api", "inputs": {"symbolGraphPath": "graphs"}});
    let dumped = |swift: &str, scratch: Option<&str>| Graphs::Dumped {
        swift: swift.into(),
        scratch: scratch.map(str::to_owned),
    };
    for (package, graphs, modules, inputs) in [
        ("", dumped("swift", None), None, json!({"packagePath": ""})),
        (".", Graphs::Imported(" ".into()), None, json!({"symbolGraphPath": " "})),
        (
            ".",
            Graphs::Imported("nope".into()),
            Some(vec!["Ledger".to_owned(), String::new()]),
            json!({"symbolGraphPath": "nope", "modules": ["Ledger", ""]}),
        ),
        ("nope", dumped("", None), None, json!({"packagePath": "nope", "swiftPath": ""})),
        (".", dumped("swift", Some("")), None, json!({"scratchPath": ""})),
    ] {
        let cx = testing::context(root.path(), definition.clone()).with_files(vec![]);
        let by_hand = Pipeline::from(vec![graphs_stage(package.into(), graphs, modules), declarations()]);
        let failure = extract(&cx, |_| by_hand).expect_err(&inputs.to_string());
        let input = options(&json!({"inputs": inputs})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{inputs}");
    }
}
