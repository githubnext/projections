//! The factories work as their inputs do: the files stage rejects what the definition's inputs reject, before it reads
//! anything, and a pipeline made by hand from the options the definition gives reads the routes as it does.

use projections_extractor_rails_routing::options::Options;
use projections_extractor_rails_routing::{Dsl, Pipeline, defaults, entities_stage, evaluate_stage, extract, files, options};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::path::Path;

fn run(root: &Path, inputs: Value, compose: impl FnOnce(&Options) -> Pipeline) -> Result<Value, String> {
    let definition = json!({"id": "routes", "extractor": "rails-routes", "inputs": inputs});
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose)).map_err(|error| format!("{error:#}"))
}

fn by_hand(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        files(options.routes.clone(), options.inflections.clone()),
        evaluate_stage(Dsl::rails()),
        entities_stage(),
    ])
}

fn list(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

#[test]
fn the_files_stage_rejects_what_the_inputs_reject_before_reading_anything() {
    let empty = tempfile::tempdir().unwrap();
    for (given, inputs) in [
        (
            Options {
                routes: Some(list(&[])),
                ..Options::default()
            },
            json!({"routes": []}),
        ),
        (
            Options {
                routes: Some(list(&[""])),
                ..Options::default()
            },
            json!({"routes": ""}),
        ),
        (
            Options {
                routes: Some(list(&["config/routes.rb", " "])),
                ..Options::default()
            },
            json!({"routes": ["config/routes.rb", " "]}),
        ),
        (
            Options {
                inflections: Some(String::new()),
                ..Options::default()
            },
            json!({"inflections": ""}),
        ),
    ] {
        let input = format!("{:#}", options(&json!({"inputs": inputs})).unwrap_err());
        assert_eq!(run(empty.path(), json!({}), |_| by_hand(&given)).unwrap_err(), input, "{inputs}");
    }
}

#[test]
fn a_pipeline_made_by_hand_reads_the_routes_as_the_definition_does() {
    let storefront = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rails-routes/tests/fixtures/storefront");
    for inputs in [
        json!({}),
        json!({"routes": "./config/routes.rb"}),
        json!({"routes": ["config/routes.rb"], "inflections": "config/initializers/inflections.rb"}),
        json!({"inflections": "missing.rb"}),
    ] {
        let declared = run(&storefront, inputs.clone(), defaults);
        let given = options(&json!({"inputs": inputs})).unwrap();
        assert_eq!(run(&storefront, json!({}), |_| by_hand(&given)), declared, "{inputs}");
    }
}
