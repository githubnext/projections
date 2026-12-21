//! The factories work as their inputs do: a stage made by hand rejects what the definition's inputs reject, and the
//! conventions stage applies the rule it's given as the definition's is applied.

use projections_extractor_go_orm::conventions::{Rule, read};
use projections_extractor_go_orm::{
    Options, Pipeline, STAGE_CONVENTIONS, conventions, defaults, entities, extract, files, models_stage, options,
};
use projections_extractor_sdk::{Failed, Summaries, repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::sync::Arc;

const MAIN: &str = "package main\n\nimport (\n\t\"example.com/shop/models\"\n\t\"gorm.io/gorm\"\n)\n\nfunc migrate(db *gorm.DB) error {\n\treturn db.AutoMigrate(&models.User{})\n}\n";
const MODELS: &str = "package models\n\ntype User struct {\n\tID uint `gorm:\"primaryKey\"`\n}\n";

fn run(root: &Path, inputs: Value, compose: impl FnOnce(&Options) -> Pipeline) -> anyhow::Result<Value> {
    let definition = json!({"id": "schema", "extractor": "go-orm-schema", "inputs": inputs});
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose))
}

#[test]
fn the_files_stage_rejects_what_the_inputs_reject() {
    let root = tempfile::tempdir().unwrap();
    let list = |paths: &[&str]| paths.iter().map(|path| (*path).to_owned()).collect::<Vec<_>>();
    for (paths, exclude, inputs) in [
        (Some(list(&[])), list(&[]), json!({"paths": []})),
        (Some(list(&[""])), list(&[]), json!({"paths": [""]})),
        (Some(list(&["models", " "])), list(&[]), json!({"paths": ["models", " "]})),
        (None, list(&["cmd", ""]), json!({"exclude": ["cmd", ""]})),
    ] {
        let by_hand = Pipeline::from(vec![files(paths, exclude), models_stage(), conventions(None), entities(true)]);
        let failure = run(root.path(), json!({}), |_| by_hand).expect_err(&inputs.to_string());
        let input = options(&json!({"inputs": inputs})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{inputs}");
    }
}

#[test]
fn a_single_path_or_exclusion_is_checked_as_a_list_of_one_is() {
    for (single, list) in [
        (json!({"paths": ""}), json!({"paths": [""]})),
        (json!({"paths": " "}), json!({"paths": [" "]})),
        (json!({"exclude": ""}), json!({"exclude": [""]})),
    ] {
        let failure = options(&json!({"inputs": single})).expect_err(&single.to_string());
        let input = options(&json!({"inputs": list})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{single}");
    }
}

#[test]
fn the_conventions_and_entities_stages_apply_what_they_are_given_as_the_definition_s() {
    let root = tempfile::tempdir().unwrap();
    for (path, text) in [
        ("go.mod", "module example.com/shop\n\ngo 1.22\n"),
        ("cmd/server/main.go", MAIN),
        ("models/models.go", MODELS),
    ] {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let inputs = json!({"conventions": {"naming": {"tables": {"prefix": "shop_"}}}, "inferForeignKeys": false});
    let declared = run(root.path(), inputs.clone(), defaults).unwrap();
    assert!(declared.to_string().contains("shop_users"), "{declared}");
    let rule = read(&inputs).unwrap().map(Arc::new);
    let by_hand = Pipeline::from(vec![files(None, vec![]), models_stage(), conventions(rule), entities(false)]);
    assert_eq!(run(root.path(), json!({}), |_| by_hand).unwrap(), declared);
}

#[test]
fn the_conventions_stage_rejects_a_rule_the_definition_s_naming_rejects() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("main.go"), MAIN).unwrap();
    fs::create_dir_all(root.path().join("models")).unwrap();
    fs::write(root.path().join("models/user.go"), MODELS).unwrap();
    let long = "x".repeat(129);
    let inputs = json!({"conventions": {"naming": {"tables": {"prefix": long}}}});
    let input = format!("{:#}", options(&json!({"inputs": inputs})).unwrap_err());
    let rule = Rule::Declared {
        prefix: long.clone(),
        suffix: String::new(),
        case: None,
    };
    let by_hand = defaults(&Options::default()).replace(STAGE_CONVENTIONS, conventions(Some(Arc::new(rule))));
    let failure = run(root.path(), json!({}), |_| by_hand).unwrap_err();
    assert_eq!(format!("{failure:#}"), input);
    // Its summary is the built-in's own words; the problems are its first error.
    let failed = Failed::summarized(&failure, Summaries::Sdk);
    assert_eq!(
        failed.summary,
        "inputs.conventions isn't valid: fix the convention the first error names"
    );
    assert!(
        failed
            .first
            .unwrap()
            .message
            .starts_with("/inputs/conventions/naming/tables/prefix: ")
    );
    let mut by_hand = defaults(&Options::default());
    by_hand
        .0
        .push(projections_extractor_go_orm::conventions::table_prefix("", &long, None));
    let failure = format!("{:#}", run(root.path(), json!({}), |_| by_hand).unwrap_err());
    assert!(failure.contains("Expected text of at most 128 characters"), "{failure}");
}
