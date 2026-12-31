//! The built-in's subject: the routes files it discovers, or those its definition declares, as its Ruby program reports
//! them, run with this machine's Ruby 3.3 or newer, as an extraction does. The route tables Rails' own router builds
//! from the fixtures, and how routes are read, are the Ruby library's tests (`packages/extractors/sdk-ruby/rails/test/routes`).

use projections_extractor_rails_routes::collect;
use projections_extractor_sdk::{repository_files, spawn_bounded, testing};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;

#[test]
fn discovered_or_declared_routes_files_are_the_subject_and_a_revision_without_them_is_absent() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("web/config")).unwrap();
    fs::write(root.path().join("web/config/routes.rb"), "Rails.application.routes.draw do\nend\n").unwrap();
    let path = std::env::var("PATH").unwrap_or_default();
    let run = |inputs: Value| {
        let definition = json!({"id": "routes", "extractor": "rails-routes", "inputs": inputs});
        let cx = testing::context(root.path(), definition)
            .with_files(repository_files(root.path()).unwrap())
            .with_environment(BTreeMap::from([("PATH".to_owned(), path.clone())]))
            .with_tools(|call| spawn_bounded(call.argv, call.cwd, call.stdin, call.environment, call.max_stdout));
        testing::extract(&cx, collect).unwrap()
    };
    let discovered = run(json!({}));
    assert_eq!(discovered["presence"], "present");
    assert!(discovered.get("missingInputs").is_none());
    let declared = run(json!({"routes": ["web/config/routes.rb", "api/config/routes.rb"]}));
    assert_eq!(declared["presence"], "present");
    assert_eq!(declared["missingInputs"], json!(["api/config/routes.rb"]));
    let absent = run(json!({"routes": "api/config/routes.rb"}));
    assert_eq!(absent["presence"], "absent");
}
