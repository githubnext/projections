//! The factories work as their inputs do: each stage rejects what the definition's inputs reject, before it reads
//! anything, and a pipeline made by hand from the options the definition gives reads the migrations as it does.

use projections_extractor_django::{
    Backend, Operations, Options, Pipeline, Swappable, defaults, entities, extract, files, migrations_stage, options, state_stage,
};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

fn run(root: &Path, inputs: Value, compose: impl FnOnce(&Options) -> Pipeline) -> Result<Value, String> {
    let definition = json!({"id": "database", "extractor": "django-migrations", "inputs": inputs});
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose)).map_err(|error| format!("{error:#}"))
}

fn by_hand(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        files(options.apps.clone(), options.exclude.clone()),
        migrations_stage(options.swappable.clone()),
        state_stage(options.swappable.clone(), Operations::django()),
        entities(options.backend, options.swappable.clone(), options.fields.clone()),
    ])
}

fn list(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

#[test]
fn each_stage_rejects_what_its_inputs_reject_before_reading_anything() {
    let empty = tempfile::tempdir().unwrap();
    let swappable = |user_model: &str, settings: &[(&str, &str)]| Swappable {
        user_model: user_model.to_owned(),
        settings: settings
            .iter()
            .map(|(setting, model)| ((*setting).to_owned(), (*model).to_owned()))
            .collect(),
    };
    for (given, inputs) in [
        (
            Options {
                apps: Some(list(&[""])),
                ..Options::default()
            },
            json!({"apps": [""]}),
        ),
        (
            Options {
                exclude: Some(list(&["tests/**", " "])),
                ..Options::default()
            },
            json!({"exclude": ["tests/**", " "]}),
        ),
        (
            Options {
                swappable: swappable("User", &[]),
                ..Options::default()
            },
            json!({"userModel": "User"}),
        ),
        (
            Options {
                swappable: swappable("auth.User", &[("X", "a.b.c")]),
                ..Options::default()
            },
            json!({"swappable": {"X": "a.b.c"}}),
        ),
        (
            Options {
                fields: BTreeMap::from([("x.Y".to_owned(), "Money".to_owned())]),
                ..Options::default()
            },
            json!({"fields": {"x.Y": "Money"}}),
        ),
    ] {
        let input = format!("{:#}", options(&json!({"inputs": inputs})).unwrap_err());
        assert_eq!(run(empty.path(), json!({}), |_| by_hand(&given)).unwrap_err(), input, "{inputs}");
    }
}

#[test]
fn a_pipeline_made_by_hand_reads_the_migrations_as_the_definition_does() {
    let bookshop = Path::new(env!("CARGO_MANIFEST_DIR")).join("../django-migrations/tests/fixtures/bookshop");
    for inputs in [
        json!({}),
        json!({"apps": "./bookshop/catalog/", "backend": "mysql"}),
        json!({"exclude": [], "userModel": "accounts.Customer", "swappable": {"ORDERS_MODEL": "orders.Order"}}),
        json!({"fields": {"bookshop.fields.MoneyField": "DecimalField"}, "backend": "sqlite"}),
    ] {
        let declared = run(&bookshop, inputs.clone(), defaults);
        let given = options(&json!({"inputs": inputs})).unwrap();
        assert_eq!(run(&bookshop, json!({}), |_| by_hand(&given)), declared, "{inputs}");
    }
    assert_eq!(Options::default().backend, Backend::Postgresql);
}
