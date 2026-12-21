//! The factories work as their inputs do: a stage made by hand rejects what the definition's inputs reject.

use projections_extractor_scip::{Pipeline, Source, definitions, documents, extract, graph, index, options, references};
use projections_extractor_sdk::testing;
use serde_json::json;

#[test]
fn the_index_and_documents_stages_reject_what_the_inputs_reject() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "impact", "extractor": "scip-file-references", "inputs": {"index": "index.scip"}});
    let indexer = |argv: &[&str]| Some(Source::Indexer(argv.iter().map(|argument| (*argument).to_owned()).collect()));
    for (index_root, documents_root, source, inputs) in [
        (".", ".", None, json!({})),
        (
            "",
            ".",
            Some(Source::Index("index.scip".into())),
            json!({"index": "index.scip", "root": ""}),
        ),
        (
            ".",
            "../x",
            Some(Source::Index("index.scip".into())),
            json!({"index": "index.scip", "root": "../x"}),
        ),
        (".", ".", Some(Source::Index(" ".into())), json!({"index": " "})),
        ("nope", ".", indexer(&[]), json!({"indexer": [], "root": "nope"})),
        (
            ".",
            ".",
            indexer(&["scip-typescript", ""]),
            json!({"indexer": ["scip-typescript", ""]}),
        ),
    ] {
        let cx = testing::trusted(root.path(), definition.clone()).with_files(vec![]);
        let by_hand = Pipeline::from(vec![
            index(index_root.into(), source),
            documents(documents_root.into()),
            definitions(),
            references(),
            graph(),
        ]);
        let failure = extract(&cx, |_| by_hand).expect_err(&inputs.to_string());
        let input = options(&json!({"inputs": inputs})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{inputs}");
    }
}
