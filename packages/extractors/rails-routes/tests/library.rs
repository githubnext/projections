//! The `githubnext-projections-rails` library's routes tests (`packages/extractors/sdk-ruby/rails/test/routes`), its
//! extension conformance test and golden test among them, run with this machine's Ruby and the SDK beside it. And the
//! programs the built-in declares it runs.
#![allow(
    clippy::disallowed_methods,
    reason = "tests start their fixtures' programs directly; extractors start theirs through Context::tool"
)]

use std::path::Path;
use std::process::Command;

#[test]
fn the_librarys_routes_tests_pass() {
    let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sdk-ruby/rails");
    let output = Command::new("ruby")
        .args([
            "-w",
            "-Ilib",
            "-I../lib",
            "-Itest",
            "-e",
            "Dir.glob(\"test/routes/**/*_test.rb\").sort.each { |file| require File.expand_path(file) }",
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
fn the_program_it_runs_is_the_machines_ruby() {
    use projections_extractor_rails_routes::programs;
    use serde_json::json;

    let named = |inputs| programs(&inputs).into_iter().map(|program| program.program).collect::<Vec<_>>();
    assert_eq!(named(json!({})), ["ruby"]);
    assert_eq!(named(json!({"routes": "config/routes.rb"})), ["ruby"]);
}
