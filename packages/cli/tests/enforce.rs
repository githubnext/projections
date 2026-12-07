//! `projections enforce`: a projection's structural rules, read from the
//! revision it extracts, judge that extraction; `--record` rewrites the rules
//! file; `projections check` runs the rule tests and the rules; `show --all`,
//! the projection step, carries each verification document.

use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, process::Output};

fn git(root: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .current_dir(root)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

fn cli(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_projections"))
        .args(args)
        .current_dir(root)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap()
}

fn extraction(relationships: &[(&str, &str)]) -> Value {
    let entity = |id: &str| json!({"id": id, "kind": "package", "label": id, "data": {"name": id}});
    json!({"protocolVersion": 0, "schema": "graph/v0",
        "entities": [entity("ui"), entity("api"), entity("db")],
        "relationships": relationships.iter().map(|(from, to)| json!({"id": format!("{from}->{to}"), "kind": "depends-on", "from": from, "to": to})).collect::<Vec<_>>()})
}

const RULES: &str = "format: projections.rules
version: 0
selectors:
  entities:
    ui: {description: The UI., name: ui}
rules:
  # The UI goes through the API.
  - id: ui-never-uses-db
    description: The UI never depends on the database directly.
    enforcement: required
    never:
      select: {from: ui, to: {name: db}}
      reach: direct
";

const TESTS: &str = "format: projections.rule-tests
version: 0
cases:
  - name: the UI on the database
    extraction:
      protocolVersion: 0
      schema: graph/v0
      entities:
        - {id: u, kind: package, label: u, data: {name: ui}}
        - {id: d, kind: package, label: d, data: {name: db}}
        - {id: a, kind: package, label: a, data: {name: api}}
      relationships:
        - {id: ud, kind: depends-on, from: u, to: d}
    expect:
      ui-never-uses-db: {outcome: violation, violations: [{from: u, to: d}]}
  - name: through the API
    extraction:
      protocolVersion: 0
      schema: graph/v0
      entities:
        - {id: u, kind: package, label: u, data: {name: ui}}
        - {id: d, kind: package, label: d, data: {name: db}}
        - {id: a, kind: package, label: a, data: {name: api}}
      relationships:
        - {id: ua, kind: depends-on, from: u, to: a}
    expect:
      ui-never-uses-db: {outcome: pass}
";

fn repository(relationships: &[(&str, &str)]) -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    git(root, &["init", "--template=", "--quiet"]);
    fs::create_dir_all(root.join(".github/projections")).unwrap();
    fs::write(
        root.join(".github/projections/deps.json"),
        json!({"id": "deps", "renderer": "graph", "extractor": {"command": ["node", "extract.mjs"]}}).to_string(),
    )
    .unwrap();
    fs::write(
        root.join("extract.mjs"),
        "import {readFileSync} from 'node:fs'\nprocess.stdout.write(readFileSync('extraction.json'))\n",
    )
    .unwrap();
    fs::write(root.join("extraction.json"), extraction(relationships).to_string()).unwrap();
    fs::write(root.join(".github/projections/deps.rules.yaml"), RULES).unwrap();
    fs::write(root.join(".github/projections/deps.rules.test.yaml"), TESTS).unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    directory
}

fn enforce(root: &Path, extra: &[&str]) -> (Value, Output) {
    let mut args = vec!["enforce", "--trust", "--json"];
    args.extend(extra);
    let output = cli(root, &args);
    let report = serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
        panic!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    });
    (report, output)
}

#[test]
fn a_required_rule_fails_until_its_violation_is_fixed_or_excepted() {
    let directory = repository(&[("ui", "api"), ("ui", "db")]);
    let root = directory.path();
    let (report, output) = enforce(root, &[]);
    assert_eq!(output.status.code(), Some(1), "{report:#}");
    assert_eq!(report["format"], "projections.enforce");
    let verification = &report["projections"][0];
    assert_eq!(verification["format"], "projections.verification");
    assert_eq!(verification["rules"]["path"], ".github/projections/deps.rules.yaml");
    assert_eq!(verification["extraction"]["canonicalInputs"], true);
    assert_eq!(verification["results"][0]["violations"][0]["from"], "ui");
    let text = String::from_utf8(cli(root, &["enforce", "--trust"]).stdout).unwrap();
    assert!(
        text.contains("✗ `ui` depends-on `db`: `ui` never reaches the rule's `to` (ui-never-uses-db)."),
        "{text}"
    );
    assert!(text.ends_with("Structural verification: fail (1 projection)\n"), "{text}");

    // An exception with a reason accepts it.
    let excepted =
        format!("{RULES}    exceptions:\n      - {{from: ui, to: db, reason: The UI reads reports directly until they move.}}\n");
    fs::write(root.join(".github/projections/deps.rules.yaml"), &excepted).unwrap();
    let (report, output) = enforce(root, &[]);
    assert!(output.status.success(), "{report:#}");
    assert_eq!(report["projections"][0]["results"][0]["outcome"], "violation");
    assert_eq!(report["projections"][0]["results"][0]["enforcement"], "pass");

    // Once the violation is gone, the exception is stale, and recording removes it, keeping the comment above the rule.
    fs::write(root.join("extraction.json"), extraction(&[("ui", "api")]).to_string()).unwrap();
    let (report, output) = enforce(root, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        report["projections"][0]["results"][0]["staleExceptions"],
        json!(["/rules/0/exceptions/0"])
    );
    let (report, output) = enforce(root, &["--record"]);
    assert!(output.status.success(), "{report:#}{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(fs::read_to_string(root.join(".github/projections/deps.rules.yaml")).unwrap(), RULES);
}

#[test]
fn record_add_writes_an_entry_whose_reason_someone_must_write() {
    let directory = repository(&[("ui", "db")]);
    let root = directory.path();
    let (report, output) = enforce(root, &["--record", "--add"]);
    // The file doesn't load until the added entry has a reason.
    assert_eq!(output.status.code(), Some(1), "{report:#}");
    let rules = fs::read_to_string(root.join(".github/projections/deps.rules.yaml")).unwrap();
    assert!(
        rules.ends_with("    exceptions:\n      - from: ui\n        to: db\n        reason: ''\n"),
        "{rules}"
    );
    assert!(report["projections"][0]["error"]["message"].as_str().unwrap().contains("reason"));
    assert!(String::from_utf8_lossy(&output.stderr).contains("Write a reason for each added exception"));
}

#[test]
fn check_runs_the_rule_tests_and_the_rules_and_show_all_carries_the_verification() {
    let directory = repository(&[("ui", "db")]);
    let root = directory.path();
    let output = cli(root, &["check", "-p", "deps", "--no-render", "--trust", "--json"]);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let steps = report["projections"][0]["steps"].as_array().unwrap();
    let step = |id: &str| {
        steps
            .iter()
            .find(|step| step["id"] == id)
            .unwrap_or_else(|| panic!("{id}: {report:#}"))
    };
    assert_eq!(step("rule-tests")["status"], "pass", "{report:#}");
    assert_eq!(step("rules")["status"], "fail");
    assert_eq!(step("rules")["verification"]["enforcement"], "fail");

    let output = cli(root, &["show", "--all", "--trust", "--json"]);
    let batch: Value = serde_json::from_slice(&output.stdout).unwrap();
    // The projection step reports the verification; extraction succeeded, so the batch doesn't fail.
    assert!(output.status.success());
    assert_eq!(batch["results"][0]["verification"]["enforcement"], "fail");

    // A rule test that expects the wrong thing fails the step, and says what the rule found.
    let wrong = TESTS.replace("{outcome: pass}", "{outcome: violation, violations: [{from: u, to: a}]}");
    fs::write(root.join(".github/projections/deps.rules.test.yaml"), wrong).unwrap();
    let output = cli(root, &["check", "-p", "deps", "--no-render", "--trust"]);
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("fail Rule tests"), "{text}");
    assert!(
        text.contains("through the API: ui-never-uses-db: expected outcome \"violation\", got pass"),
        "{text}"
    );
}
