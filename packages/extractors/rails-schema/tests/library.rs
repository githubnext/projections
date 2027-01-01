//! The `githubnext-projections-rails` library's own tests (`packages/extractors/sdk-ruby/rails/test`), its extension
//! conformance test among them, run with this machine's Ruby and the SDK beside it. And the programs the built-in
//! declares it runs.
#![allow(
    clippy::disallowed_methods,
    reason = "tests start their fixtures' programs directly; extractors start theirs through Context::tool"
)]

use std::path::Path;
use std::process::Command;

#[test]
fn the_librarys_own_tests_pass() {
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sdk-ruby/rails");
    let output = Command::new("ruby")
        .args([
            "-w",
            "-Ilib",
            "-I../lib",
            "-Itest",
            "-e",
            // The routes tests are rails-routes' own (its tests/library.rs).
            "Dir.glob(\"test/**/*_test.rb\").reject { |file| file.start_with?(\"test/routes/\") }.sort.each { |file| require File.expand_path(file) }",
        ])
        .current_dir(&library)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("LANG", "C.UTF-8")
        .output()
        .expect("Ruby 3.3 or newer is required to test the Rails library");
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn the_program_it_runs_is_the_machines_ruby_but_not_for_a_snapshot() {
    use projections_extractor_rails_schema::programs;
    use serde_json::json;

    let named = |inputs| programs(&inputs).into_iter().map(|program| program.program).collect::<Vec<_>>();
    assert_eq!(named(json!({})), ["ruby"]);
    assert_eq!(named(json!({"schema": "db/structure.sql"})), ["ruby"]);
    assert!(named(json!({"snapshot": "schema.json"})).is_empty());
}
