//! The factories and helpers work as their inputs do: they reject what the definition's inputs reject, running the
//! application after the trust it requires, before they read or run anything; and a pipeline made by hand from the
//! options the definition gives draws the bean model as the built-in does.

use projections_extractor_sdk::testing;
use projections_extractor_spring_beans::{
    Application, Build, Include, Model, Options, Pipeline, analyze, compose, defaults, dependencies, extract, metadata, options,
    registrations, select,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn model() -> Model {
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("../spring-di/tests/fixtures/goldens/gradle.model.json");
    serde_json::from_str(&fs::read_to_string(golden).unwrap()).unwrap()
}

fn input_error(inputs: Value) -> String {
    format!("{:#}", options(&json!({"inputs": inputs})).unwrap_err())
}

fn definition(inputs: Value) -> Value {
    json!({"id": "beans", "extractor": "spring-di", "inputs": inputs})
}

fn by_hand(include: Include, properties: BTreeMap<String, String>) -> Pipeline {
    Pipeline::from(vec![
        select(include),
        registrations(),
        dependencies(),
        metadata(include, properties),
    ])
}

fn property(name: &str, value: &str) -> BTreeMap<String, String> {
    BTreeMap::from([(name.to_owned(), value.to_owned())])
}

#[test]
fn the_metadata_stage_rejects_the_properties_the_input_rejects() {
    for (name, value) in [("", "x"), ("a=b", "x"), ("a", "two\nlines")] {
        let input = input_error(json!({"properties": {name: value}}));
        let error = format!(
            "{:#}",
            compose(model(), &by_hand(Include::Application, property(name, value))).unwrap_err()
        );
        assert!(error.ends_with(&input), "{error}");
    }
}

#[test]
fn reading_the_application_rejects_what_the_inputs_reject_before_it_looks_for_the_project() {
    // An empty revision has no project, which reading returns early for.
    let empty = tempfile::tempdir().unwrap();
    let cx = testing::trusted(empty.path(), definition(json!({})));
    let given = |change: fn(&mut Options)| {
        let mut options = Options::default();
        change(&mut options);
        format!("{:#}", Application::read(&cx, &options).unwrap_err())
    };
    assert_eq!(
        given(|options| options.project = String::new()),
        input_error(json!({"project": ""}))
    );
    assert_eq!(
        given(|options| options.main_class = Some(" ".into())),
        input_error(json!({"mainClass": " "}))
    );
    assert_eq!(
        given(|options| options.properties = property("a=b", "x")),
        input_error(json!({"properties": {"a=b": "x"}}))
    );
    assert_eq!(
        given(|options| options.profiles = Some(vec![String::new()])),
        input_error(json!({"profiles": [""]}))
    );
}

#[test]
fn analysis_rejects_an_application_its_inputs_would_reject_before_it_runs_anything() {
    let root = tempfile::tempdir().unwrap();
    let cx = testing::trusted(root.path(), definition(json!({})));
    let application = |main_class: Option<&str>, properties: BTreeMap<String, String>, project: PathBuf| Application {
        project,
        build: Build::Gradle,
        main_class: main_class.map(str::to_owned),
        properties,
    };
    let here = root.path().to_path_buf();
    let error = |application: Application| format!("{:#}", analyze(&cx, &application).unwrap_err());
    assert_eq!(
        error(application(Some(""), BTreeMap::new(), here.clone())),
        input_error(json!({"mainClass": ""}))
    );
    assert_eq!(
        error(application(None, property("a", "two\nlines"), here.clone())),
        input_error(json!({"properties": {"a": "two\nlines"}}))
    );
    let missing = error(application(None, BTreeMap::new(), here.join("missing")));
    assert_eq!(
        missing,
        "inputs.project isn't a directory in the repository: set it to the Spring Boot application's project directory. First: inputs.project must be the application's project directory"
    );
    // Running the application requires trust before anything is checked.
    let untrusted = testing::context(root.path(), definition(json!({})));
    let failure = format!(
        "{:#}",
        analyze(&untrusted, &application(Some(""), BTreeMap::new(), here)).unwrap_err()
    );
    assert!(failure.contains("--trust"), "{failure}");
}

#[test]
fn running_the_application_requires_trust_before_its_inputs_are_read() {
    let empty = tempfile::tempdir().unwrap();
    let cx = testing::context(empty.path(), definition(json!({"project": 3})));
    let failure = format!("{:#}", extract(&cx, defaults).unwrap_err());
    assert!(failure.contains("--trust"), "{failure}");
    // A snapshot runs nothing, so it needs no trust.
    let cx = testing::context(empty.path(), definition(json!({"snapshot": "missing.json"})));
    assert!(extract(&cx, defaults).is_ok());
}

#[test]
fn a_pipeline_made_by_hand_draws_the_model_as_the_definition_does() {
    for inputs in [
        json!({}),
        json!({"include": "all"}),
        json!({"properties": {"spring.datasource.url": "jdbc:h2:mem:x"}, "profiles": ["prod", "eu"]}),
    ] {
        let given = options(&json!({"inputs": inputs})).unwrap();
        let declared = compose(model(), &defaults(&given)).unwrap();
        let made = compose(model(), &by_hand(given.include, given.effective_properties())).unwrap();
        assert_eq!(made, declared, "{inputs}");
    }
}
