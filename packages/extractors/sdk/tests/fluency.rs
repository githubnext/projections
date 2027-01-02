use projections_extractor_sdk::contract::FACTS;
use projections_extractor_sdk::fluency::{self, FactPath};
use projections_extractor_sdk::pipeline::{self, Plain};

type Stage = pipeline::Stage<Plain<()>>;
type Pipeline = pipeline::Pipeline<Plain<()>>;

/// The paths of `api/v0`'s facts, but `["contract", "printed"]`.
fn all_but_printed() -> Vec<FactPath> {
    FACTS
        .iter()
        .filter(|fact| fact.owner == "api/v0" && fact.path != ["contract", "printed"])
        .map(|fact| fact.path.iter().map(|key| (*key).to_owned()).collect())
        .collect()
}

#[test]
fn a_dropped_stage_leaves_its_facts_unrecorded() {
    let mut declarations = Stage::new("declarations", |_| Ok(()));
    declarations.facts = all_but_printed();
    let printed = Stage::new("printed", |_| Ok(())).with_facts(&[&["contract", "printed"]]);
    let whole = Pipeline::from(vec![declarations, printed]);
    let recorded = whole.run(&mut ()).unwrap();
    let stated = fluency::state("api/v0", &[], &recorded).unwrap();
    assert_eq!(
        serde_json::to_value(&stated).unwrap(),
        serde_json::json!({"fluency": {"api/v0": 3}})
    );

    let recorded = whole.without("printed").run(&mut ()).unwrap();
    let stated = fluency::state("api/v0", &[], &recorded).unwrap();
    assert_eq!(stated.unrecorded, Some(vec![vec!["contract".to_owned(), "printed".to_owned()]]));
    assert_eq!(fluency::state("graph/v0", &[], &[]).unwrap(), fluency::Fluency::default());
}

#[test]
fn a_path_that_names_no_fact_fails() {
    let recorded = Stage::new("typo", |_| Ok(())).with_facts(&[&["contract", "nonsense"]]).facts;
    let error = fluency::state("api/v0", &[], &recorded).unwrap_err();
    assert_eq!(
        error.to_string(),
        r#"["contract","nonsense"] names no fact of api/v0 or the vocabularies the extraction follows"#
    );
}
