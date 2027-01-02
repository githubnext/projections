//! Comparator tests: `projections check` runs the `*.comparator.test.yaml`
//! beside a projection's comparator file, and every such file in this repository (the
//! examples, the first-party comparators and the `init` template) passes, run
//! by the same code. `UPDATE_COMPARATOR_TESTS=1` writes this repository's
//! snapshots instead, as `projections check --update` does.

mod support;

use projections_cli::comparator_tests::{self, Context};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

fn walk(directory: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if entry.file_type().unwrap().is_dir() {
            if !["node_modules", "target", "dist", ".git", "storybook-static"].contains(&name.as_str()) {
                walk(&path, files);
            }
        } else if name.ends_with(".comparator.test.yaml") || name.ends_with(".comparator.test.yml") {
            files.push(path);
        }
    }
}

#[test]
fn every_comparator_test_file_in_the_repository_passes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let mut files = Vec::new();
    walk(&root, &mut files);
    files.sort();
    let found: Vec<String> = files
        .iter()
        .map(|file| file.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/"))
        .collect();
    let update = std::env::var_os("UPDATE_COMPARATOR_TESTS").is_some();
    let mut problems = String::new();
    for file in &files {
        let report = comparator_tests::run_file(
            file,
            &Context {
                update,
                ..Context::new(&root)
            },
        );
        let step = comparator_tests::step(&report);
        // Revision cases need a projection; the repository's own tests use fixtures.
        if step["status"] != "pass" || report.cases.iter().any(|case| case["status"] != "pass") {
            problems.push_str(&format!(
                "{}: {}\n{}",
                report.path,
                step["message"].as_str().unwrap_or_default(),
                comparator_tests::text(&step)
            ));
        }
        for written in &report.written {
            eprintln!("wrote {written}");
        }
    }
    assert!(problems.is_empty(), "{problems}");
    for expected in [
        "packages/cli/templates/starter.comparator.test.yaml",
        "packages/comparators/api-compatibility/api-compatibility.comparator.test.yaml",
        "packages/comparators/runtime-policy/runtime-policy.comparator.test.yaml",
        "packages/comparators/agentic-workflows/agentic-workflows.comparator.test.yaml",
        "examples/comparators/moved-components/moved-components.comparator.test.yaml",
        "examples/comparators/priority-order/priority-order.comparator.test.yaml",
    ] {
        assert!(found.contains(&expected.to_owned()), "{expected} is missing: {found:?}");
    }
}

fn git(root: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "user.name=Comparator tests",
            "-c",
            "user.email=tests@example.invalid",
        ])
        .args(args)
        .current_dir(root)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
}

fn cli(root: &Path, args: &[&str]) -> Output {
    crate::support::projections()
        .args(args)
        .current_dir(root)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap()
}

const EXAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/comparators/priority-order");

/// A repository with two projections: `deps` uses the priority order rules
/// (and their fixtures) in `tools/`, `plain` the default comparator.
fn repository() -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    git(root, &["init", "--template=", "--quiet"]);
    fs::create_dir_all(root.join("tools/fixtures")).unwrap();
    fs::create_dir_all(root.join(".projections")).unwrap();
    fs::copy(
        format!("{EXAMPLE}/priority-order.comparator.yaml"),
        root.join("tools/priority.comparator.yaml"),
    )
    .unwrap();
    for name in ["before.json", "after.json"] {
        fs::copy(format!("{EXAMPLE}/fixtures/{name}"), root.join("tools/fixtures").join(name)).unwrap();
    }
    for (id, comparator) in [
        (
            "deps",
            json!({"file": "tools/priority.comparator.yaml", "options": {"priority": ["package:@acme/core"]}}),
        ),
        ("plain", Value::Null),
    ] {
        let mut definition = json!({"id": id, "renderer": "graph",
            "extractor": {"command": ["node", "extract.mjs"]}});
        if !comparator.is_null() {
            definition["comparator"] = comparator;
        }
        crate::support::write(
            root.join(format!(".projections/{id}/projection.json")),
            serde_json::to_vec(&definition).unwrap(),
        )
        .unwrap();
    }
    git(root, &["add", "."]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    directory
}

/// The `comparator-tests` step of `projections check -p <id> --no-render --json`, and the text report.
fn step(root: &Path, id: &str, extra: &[&str]) -> (Value, String) {
    let mut args = vec!["check", "-p", id, "--no-render", "--json"];
    args.extend(extra);
    let output = cli(root, &args);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
        panic!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    });
    let step = report["projections"][0]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|step| step["id"] == "comparator-tests")
        .cloned()
        .unwrap();
    let text_args: Vec<&str> = args.iter().copied().filter(|arg| *arg != "--json").collect();
    let text = String::from_utf8(cli(root, &text_args).stdout).unwrap();
    (step, text)
}

const TESTS: &str = "format: projections.comparator-tests
version: 0
cases:
  - name: core leads
    before: fixtures/before.json
    after: {file: fixtures/after.json}
    expect:
      order: [package:@acme/core, package:@acme/docs-site]
      changes:
        - {item: package:@acme/billing, status: added}
  - name: whole comparison
    before: fixtures/before.json
    after: fixtures/after.json
    options: {}
    snapshot: snapshots/plain.json
";

#[test]
fn check_runs_the_tests_beside_comparator_files() {
    let directory = repository();
    let root = directory.path();

    let (built_in, _) = step(root, "plain", &[]);
    assert_eq!(built_in["status"], "skip", "{built_in}");

    // Without tests, a warning says where they go.
    let (missing, _) = step(root, "deps", &[]);
    assert_eq!(missing["status"], "warn");
    assert_eq!(missing["file"], "tools/priority.comparator.test.yaml");
    assert_eq!(
        missing["message"],
        "No tests beside tools/priority.comparator.yaml: add tools/priority.comparator.test.yaml (projections help authoring)"
    );

    // A missing snapshot fails until --update writes it.
    fs::write(root.join("tools/priority.comparator.test.yaml"), TESTS).unwrap();
    let (unwritten, _) = step(root, "deps", &[]);
    assert_eq!(unwritten["status"], "fail", "{unwritten}");
    assert_eq!(unwritten["message"], "1 of 2 cases failed: whole comparison");
    assert_eq!(unwritten["cases"][0]["status"], "pass");
    let case = &unwritten["cases"][1];
    assert_eq!(case["id"], "whole comparison");
    assert_eq!(
        case["location"],
        json!({"path": "tools/priority.comparator.test.yaml", "line": 11, "column": 11})
    );
    assert!(case["durationMs"].is_u64());
    assert_eq!(
        case["failures"],
        json!([{"expectation": "/cases/1/snapshot",
            "message": "No snapshot snapshots/plain.json yet; run projections check --update to write it",
            "location": {"path": "tools/priority.comparator.test.yaml", "line": 15, "column": 15}}])
    );

    let (updated, _) = step(root, "deps", &["--update"]);
    assert_eq!(updated["status"], "pass", "{updated}");
    assert_eq!(updated["written"], json!(["tools/snapshots/plain.json"]));
    assert_eq!(updated["message"], "2 cases pass; wrote tools/snapshots/plain.json");
    let snapshot = fs::read_to_string(root.join("tools/snapshots/plain.json")).unwrap();
    assert!(snapshot.starts_with("{\n  \"changes\": [\n"));
    assert!(snapshot.ends_with("}\n"));
    let (passing, text) = step(root, "deps", &[]);
    assert_eq!(passing["status"], "pass");
    assert_eq!(passing["message"], "2 cases pass");
    assert!(text.contains("  pass Comparator tests: 2 cases pass\n"), "{text}");

    // --coverage reports which of the rules the cases ran, and where the rest are.
    let (covered, text) = step(root, "deps", &["--coverage"]);
    assert_eq!(covered["status"], "pass", "{covered}");
    let coverage = &covered["coverage"];
    assert_eq!(coverage["comparator"], "tools/priority.comparator.yaml");
    assert_eq!(coverage["entries"]["format"], "projections.rules-coverage");
    let expressions = &coverage["summary"]["expressions"];
    assert!(
        expressions["covered"].as_u64().unwrap() < expressions["total"].as_u64().unwrap(),
        "{coverage}"
    );
    assert!(
        covered["message"]
            .as_str()
            .unwrap()
            .starts_with("2 cases pass; coverage: functions 0/0 (100.0%), expressions "),
        "{covered}"
    );
    // The options checks never fail in these cases, so their messages never run.
    assert!(
        coverage["uncovered"]
            .as_array()
            .unwrap()
            .contains(&json!({"category": "expressions",
            "path": "/checks/0/message", "line": 14, "column": 7, "message": "/checks/0/message never ran"})),
        "{coverage}"
    );
    assert!(
        text.contains("         uncovered tools/priority.comparator.yaml:14:7 /checks/0/message never ran\n"),
        "{text}"
    );

    // A failed expectation names its place in the file and shows the difference.
    fs::write(
        root.join("tools/priority.comparator.test.yaml"),
        TESTS.replace("status: added", "status: removed"),
    )
    .unwrap();
    let (failing, text) = step(root, "deps", &[]);
    assert_eq!(failing["status"], "fail");
    let failure = &failing["cases"][0]["failures"][0];
    assert_eq!(failure["expectation"], "/cases/0/expect/changes/0/status");
    assert_eq!(
        failure["message"],
        "Change `package:@acme/billing` has status \"added\"; expected \"removed\""
    );
    assert_eq!(
        failure["location"],
        json!({"path": "tools/priority.comparator.test.yaml", "line": 10, "column": 49})
    );
    assert_eq!((&failure["expected"], &failure["actual"]), (&json!("removed"), &json!("added")));
    assert_eq!(failure["diff"], "--- expected\n+++ actual\n-\"removed\"\n+\"added\"");
    assert!(
        text.contains("  fail Comparator tests: 1 of 2 cases failed: core leads\n         fail core leads (tools/priority.comparator.test.yaml:4:11)\n           tools/priority.comparator.test.yaml:10:49 /cases/0/expect/changes/0/status: Change `package:@acme/billing` has status \"added\"; expected \"removed\"\n             --- expected\n"),
        "{text}"
    );
    let exit = cli(root, &["check", "-p", "deps", "--no-render"]);
    assert!(!exit.status.success());

    // A snapshot that no longer matches shows the diff.
    fs::write(root.join("tools/priority.comparator.test.yaml"), TESTS).unwrap();
    fs::write(
        root.join("tools/snapshots/plain.json"),
        snapshot.replace("\"kind\": \"add\"", "\"kind\": \"restructure\""),
    )
    .unwrap();
    let (stale, _) = step(root, "deps", &[]);
    let failure = &stale["cases"][1]["failures"][0];
    assert!(
        failure["message"]
            .as_str()
            .unwrap()
            .starts_with("The comparison differs from the snapshot snapshots/plain.json"),
        "{failure}"
    );
    assert!(
        failure["diff"]
            .as_str()
            .unwrap()
            .contains("-      \"kind\": \"restructure\"\n+      \"kind\": \"add\""),
        "{failure}"
    );

    // A test file that isn't valid reports where.
    fs::write(
        root.join("tools/priority.comparator.test.yaml"),
        TESTS.replace("    options: {}\n", "    option: {}\n"),
    )
    .unwrap();
    let (invalid, text) = step(root, "deps", &[]);
    assert_eq!(invalid["status"], "fail");
    assert_eq!(
        invalid["diagnostics"],
        json!([{"pointer": "/cases/1/option",
            "message": "Unknown field `option` in A case; expected `name`, `before`, `after`, `options`, `expect`, `snapshot`",
            "location": {"path": "tools/priority.comparator.test.yaml", "line": 14, "column": 13}}])
    );
    assert!(
        text.contains("         tools/priority.comparator.test.yaml:14:13: Unknown field `option`"),
        "{text}"
    );
}

#[test]
fn a_nested_project_s_comparator_tests_and_coverage_resolve_within_it() {
    // The same projection, moved with its rules and tests into a nested project: its paths stay as written.
    let directory = repository();
    let root = directory.path();
    fs::write(root.join("tools/priority.comparator.test.yaml"), TESTS).unwrap();
    fs::create_dir_all(root.join("app")).unwrap();
    for name in ["tools", ".projections"] {
        fs::rename(root.join(name), root.join("app").join(name)).unwrap();
    }
    let app = root.join("app");
    let (written, _) = step(&app, "deps", &["--update"]);
    assert_eq!(written["status"], "pass", "{written}");
    assert_eq!(written["written"], json!(["app/tools/snapshots/plain.json"]));
    let (covered, text) = step(&app, "deps", &["--coverage"]);
    assert_eq!(covered["status"], "pass", "{covered}");
    assert_eq!(covered["file"], "app/tools/priority.comparator.test.yaml");
    assert_eq!(covered["coverage"]["comparator"], "app/tools/priority.comparator.yaml");
    assert!(
        text.contains("         uncovered app/tools/priority.comparator.yaml:14:7 /checks/0/message never ran\n"),
        "{text}"
    );
}

#[test]
fn revision_cases_extract_with_the_working_tree_definition() {
    let directory = repository();
    let root = directory.path();
    fs::write(
        root.join("tools/priority.comparator.test.yaml"),
        "format: projections.comparator-tests\nversion: 0\ncases:\n  - name: since HEAD\n    before: {revision: HEAD}\n    after: {revision: working-tree}\n    expect: {count: {changes: 0}}\n  - name: fixtures\n    before: fixtures/before.json\n    after: fixtures/before.json\n    expect: {count: {changes: 0}}\n",
    )
    .unwrap();
    // The extractor is repository code, which runs without a flag, as a test runner runs tests: one that can't
    // extract HEAD fails the case, saying why.
    let (failing, _) = step(root, "deps", &[]);
    assert_eq!(failing["cases"][0]["status"], "fail", "{failing}");
    assert!(
        failing
            .to_string()
            .contains("Cannot extract HEAD with the working tree's definition of deps"),
        "{failing}"
    );
    #[cfg(unix)]
    {
        fs::write(
            root.join("extract.sh"),
            "cat >/dev/null\nprintf '%s' '{\"protocolVersion\":0,\"schema\":\"graph/v0\",\"entities\":[{\"id\":\"a\",\"kind\":\"item\",\"label\":\"A\"}],\"relationships\":[]}'\n",
        )
        .unwrap();
        let definition = json!({"id": "deps", "renderer": "graph",
            "extractor": {"command": ["/bin/sh", "extract.sh"], "sources": ["extract.sh"]},
            "comparator": "tools/priority.comparator.yaml"});
        crate::support::write(
            root.join(".projections/deps/projection.json"),
            serde_json::to_vec(&definition).unwrap(),
        )
        .unwrap();
        git(root, &["add", "."]);
        git(root, &["commit", "--quiet", "-m", "Extractor"]);
        let (extracted, _) = step(root, "deps", &[]);
        assert_eq!(extracted["status"], "pass", "{extracted}");
        assert_eq!(extracted["message"], "2 cases pass");
    }
}

/// `projections test`, outside CI unless `ci`: its `projections.test` document, or what it printed when it failed
/// before writing one, and whether it succeeded.
fn test_command(root: &Path, args: &[&str], ci: bool) -> (Value, String, bool) {
    let mut command = crate::support::projections();
    command
        .arg("test")
        .args(args)
        .current_dir(root)
        .env("GIT_CONFIG_GLOBAL", "/dev/null");
    for variable in ["CI", "GITHUB_ACTIONS", "GITHUB_RUN_ID"] {
        command.env_remove(variable);
    }
    if ci {
        command.env("CI", "true");
    }
    let output = command.output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (
        serde_json::from_slice(&output.stdout).unwrap_or(Value::Null),
        text,
        output.status.success(),
    )
}

fn step_ids(report: &Value) -> Vec<String> {
    report["projections"][0]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|step| step["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn test_runs_only_the_kinds_it_names() {
    let directory = repository();
    let root = directory.path();
    fs::write(root.join("tools/priority.comparator.test.yaml"), TESTS).unwrap();
    // Only comparator tests: nothing is extracted, so an extractor that can't run doesn't matter.
    let (report, text, ok) = test_command(root, &["comparators", "-p", "deps", "--update", "--json"], false);
    assert!(ok, "{text}");
    assert_eq!(report["format"], "projections.test");
    assert_eq!(report["kinds"], json!(["comparators"]));
    assert_eq!(step_ids(&report), ["definition", "comparator-tests"]);
    assert_eq!(
        report["projections"][0]["steps"][1]["written"],
        json!(["tools/snapshots/plain.json"])
    );
    let (_, text, ok) = test_command(root, &["comparators", "-p", "deps"], false);
    assert!(ok && text.ends_with("All tests passed.\n"), "{text}");
    // Without -p, the comparator test files no projection uses run too, each alone.
    fs::copy(
        root.join("tools/priority.comparator.yaml"),
        root.join("tools/other.comparator.yaml"),
    )
    .unwrap();
    fs::write(
        root.join("tools/other.comparator.test.yaml"),
        "format: projections.comparator-tests\nversion: 0\ncases:\n  - name: unchanged\n    before: fixtures/before.json\n    after: fixtures/before.json\n    expect: {count: {changes: 0}}\n",
    )
    .unwrap();
    // A folder's plain comparator.yaml is found too, though the Inspector offers only projection folders' own.
    fs::create_dir_all(root.join("tools/order")).unwrap();
    fs::copy(
        root.join("tools/priority.comparator.yaml"),
        root.join("tools/order/comparator.yaml"),
    )
    .unwrap();
    fs::write(
        root.join("tools/order/comparator.test.yaml"),
        "format: projections.comparator-tests\nversion: 0\ncases:\n  - name: unchanged\n    before: ../fixtures/before.json\n    after: ../fixtures/before.json\n    expect: {count: {changes: 0}}\n",
    )
    .unwrap();
    let (report, text, _) = test_command(root, &["comparators", "--json"], false);
    let titles: Vec<&str> = report["suites"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|suite| suite["title"].as_str())
        .collect();
    assert_eq!(
        titles,
        ["tools/order/comparator.test.yaml", "tools/other.comparator.test.yaml"],
        "{text}"
    );
    assert!(
        report["suites"].as_array().unwrap().iter().all(|suite| suite["status"] == "pass"),
        "{text}"
    );
    fs::remove_dir_all(root.join("tools/order")).unwrap();
    let (_, text, _) = test_command(root, &["comparators"], false);
    assert!(
        text.contains("Comparator tests no projection uses\n  pass tools/other.comparator.test.yaml: 1 case passes\n"),
        "{text}"
    );
    let (report, _, _) = test_command(root, &["comparators", "-p", "deps", "--json"], false);
    assert!(report.get("suites").is_none());
    fs::remove_file(root.join("tools/other.comparator.test.yaml")).unwrap();
    fs::remove_file(root.join("tools/other.comparator.yaml")).unwrap();
    // Every kind: the extractors' steps and the renderer's run too.
    let (report, _, _) = test_command(root, &["-p", "deps", "--no-browser", "--json"], false);
    assert_eq!(report["kinds"], json!(["comparators", "rules", "extractors", "renderers"]));
    let ids = step_ids(&report);
    for id in ["extract", "comparator-tests", "renderer", "render"] {
        assert!(ids.iter().any(|step| step == id), "{id}: {ids:?}");
    }
    let render = &report["projections"][0]["steps"].as_array().unwrap().last().unwrap().clone();
    assert_eq!((&render["status"], &render["message"]), (&json!("skip"), &json!("--no-browser")));
    // Renderer tests without a browser only build the renderer: nothing is extracted, so the broken extractor passes.
    let (report, text, ok) = test_command(root, &["renderers", "-p", "deps", "--no-browser", "--json"], false);
    assert!(ok, "{text}");
    assert!(!step_ids(&report).iter().any(|id| id == "extract" || id == "compare"), "{text}");
    // Naming only a renderer package's scenario narrows the renderer tests alone: the other kinds asked for still run.
    let (report, text, _) = test_command(
        root,
        &["comparators", "renderers", "-p", "deps", "--scenario", "cards", "--json"],
        false,
    );
    let tests = report["projections"][0]["steps"]
        .as_array()
        .unwrap_or_else(|| panic!("{text}"))
        .iter()
        .find(|step| step["id"] == "comparator-tests")
        .cloned()
        .unwrap();
    assert_eq!(tests["status"], "pass", "{tests}");
    // --update writes snapshots only when the comparators kind is named.
    let (_, text, ok) = test_command(root, &["-p", "deps", "--update"], false);
    assert!(!ok);
    assert!(
        text.contains("--update writes comparator tests' snapshots, so name the comparators kind"),
        "{text}"
    );
    // --from draws a saved extraction, which a run without a browser never reads.
    let (_, text, ok) = test_command(root, &["renderers", "-p", "deps", "--from", "missing.json", "--no-browser"], false);
    assert!(!ok && text.contains("cannot be used with"), "{text}");
    // A flag whose kind the run leaves out says so, rather than doing nothing.
    let (_, text, ok) = test_command(root, &["rules", "-p", "deps", "--only", "palette"], false);
    assert!(!ok);
    assert!(
        text.contains("--only belongs to the renderers tests, which this run leaves out"),
        "{text}"
    );
}

#[test]
fn test_runs_comparator_tests_in_a_repository_without_projections() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    git(root, &["init", "--template=", "--quiet"]);
    fs::create_dir_all(root.join("tools/fixtures")).unwrap();
    fs::copy(
        format!("{EXAMPLE}/priority-order.comparator.yaml"),
        root.join("tools/priority.comparator.yaml"),
    )
    .unwrap();
    fs::copy(format!("{EXAMPLE}/fixtures/before.json"), root.join("tools/fixtures/before.json")).unwrap();
    fs::write(
        root.join("tools/priority.comparator.test.yaml"),
        "format: projections.comparator-tests\nversion: 0\ncases:\n  - name: unchanged\n    before: fixtures/before.json\n    after: fixtures/before.json\n    expect: {count: {changes: 1}}\n",
    )
    .unwrap();
    // Without commits too.
    let (report, text, _) = test_command(root, &["comparators", "--json"], false);
    assert_eq!(report["suites"][0]["status"], "fail", "{text}");
    git(root, &["add", "."]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    // The suite runs, and fails, without a projection: no built-in one stands in.
    let (report, text, ok) = test_command(root, &["comparators", "--json"], false);
    assert!(!ok, "{text}");
    assert_eq!(report["projections"], json!([]), "{text}");
    assert_eq!(report["suites"][0]["status"], "fail", "{text}");
    // Other kinds still need a projection.
    let (_, text, ok) = test_command(root, &["rules"], false);
    assert!(!ok && text.contains("This repository defines no projections yet"), "{text}");
}

#[test]
fn check_static_loads_the_comparator_file_without_running_its_tests() {
    let directory = repository();
    let root = directory.path();
    fs::write(root.join("tools/priority.comparator.test.yaml"), TESTS).unwrap();
    let static_steps = || {
        let output = cli(root, &["check", "-p", "deps", "--static", "--json"]);
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        (
            report["projections"][0]["steps"].as_array().unwrap().clone(),
            output.status.success(),
        )
    };
    // The snapshot the tests need is missing, and the extractor can't run, yet validation passes: it runs neither.
    let (steps, ok) = static_steps();
    assert!(ok, "{steps:#?}");
    let comparator = steps.iter().find(|step| step["id"] == "comparator").unwrap();
    assert_eq!(comparator["message"], "tools/priority.comparator.yaml is valid");
    assert!(!steps.iter().any(|step| step["id"] == "comparator-tests" || step["id"] == "extract"));
    fs::write(
        root.join("tools/priority.comparator.yaml"),
        "format: projections.comparator\nversion: 0\nrules: 3\n",
    )
    .unwrap();
    let (steps, ok) = static_steps();
    assert!(!ok);
    let comparator = steps.iter().find(|step| step["id"] == "comparator").unwrap();
    assert_eq!(comparator["status"], "fail", "{comparator}");
    assert!(
        comparator["message"]
            .as_str()
            .unwrap()
            .starts_with("Comparator file tools/priority.comparator.yaml is invalid"),
        "{comparator}"
    );
}

#[cfg(unix)]
#[test]
fn in_ci_test_examines_only_the_commit_checked_out() {
    let directory = repository();
    let root = directory.path();
    fs::write(
        root.join("extract.sh"),
        "cat >/dev/null\nprintf '%s' '{\"protocolVersion\":0,\"schema\":\"graph/v0\",\"entities\":[{\"id\":\"a\",\"kind\":\"item\",\"label\":\"A\"}],\"relationships\":[]}'\n",
    )
    .unwrap();
    let definition = json!({"id": "deps", "renderer": "graph",
        "extractor": {"command": ["/bin/sh", "extract.sh"], "sources": ["extract.sh"]},
        "comparator": "tools/priority.comparator.yaml"});
    crate::support::write(
        root.join(".projections/deps/projection.json"),
        serde_json::to_vec(&definition).unwrap(),
    )
    .unwrap();
    fs::write(
        root.join("tools/priority.comparator.test.yaml"),
        "format: projections.comparator-tests\nversion: 0\ncases:\n  - name: since HEAD\n    before: {revision: HEAD}\n    after: {revision: working-tree}\n    expect: {count: {changes: 0}}\n  - name: since the start\n    before: {revision: HEAD~1}\n    after: {revision: working-tree}\n    expect: {count: {changes: 0}}\n",
    )
    .unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "--quiet", "-m", "Extractor"]);
    let cases = |ci: bool| {
        let (report, text, _) = test_command(root, &["comparators", "-p", "deps", "--json"], ci);
        assert_eq!(report["format"], "projections.test", "{text}");
        report["projections"][0]["steps"][1]["cases"].clone()
    };
    // Outside CI, the earlier commit is extracted (with the working tree's program).
    assert_eq!(cases(false)[1]["status"], "pass");
    // In CI, HEAD is the commit checked out, and runs; the earlier commit is skipped, saying why.
    let ci = cases(true);
    assert_eq!(ci[0]["status"], "pass", "{ci}");
    assert_eq!(ci[1]["status"], "skip", "{ci}");
    let message = ci[1]["message"].as_str().unwrap();
    assert!(
        message.starts_with("In CI, projections test examines only the commit checked out (")
            && message.contains("and HEAD~1 is ")
            && message.ends_with("(decision 0203); the job that checks that commit out tests it"),
        "{message}"
    );
    // HEAD runs on a copy once a tracked file differs from it, and the step says why.
    fs::write(root.join("tools/fixtures/before.json"), "{}").unwrap();
    let (report, text, _) = test_command(root, &["comparators", "-p", "deps", "--json"], true);
    let details = report["projections"][0]["steps"][1]["details"].to_string();
    assert!(
        details.contains("HEAD: It ran on a copy") && details.contains("the checkout's tracked files differ from the commit"),
        "{text}"
    );
    git(root, &["checkout", "--quiet", "--", "."]);
    // --parity of another commit is skipped the same way.
    let (report, text, _) = test_command(root, &["extractors", "-p", "deps", "--parity", "HEAD~1", "--json"], true);
    let parity = report["projections"][0]["steps"]
        .as_array()
        .unwrap_or_else(|| panic!("{text}"))
        .iter()
        .find(|step| step["id"] == "parity")
        .cloned()
        .unwrap();
    assert_eq!(parity["status"], "skip", "{parity}");
}

/// A repository without commits has no definitions yet, so the tests beside its
/// comparator files are still listed; once it has commits, definitions that
/// can't be read fail the listing with why, rather than reading as none.
#[cfg(unix)]
#[test]
fn listing_tells_a_repository_without_commits_from_definitions_that_cant_be_read() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    git(root, &["init", "--template=", "--quiet"]);
    fs::create_dir_all(root.join("tools")).unwrap();
    fs::copy(
        format!("{EXAMPLE}/priority-order.comparator.yaml"),
        root.join("tools/order.comparator.yaml"),
    )
    .unwrap();
    fs::write(
        root.join("tools/order.comparator.test.yaml"),
        "format: projections.comparator-tests\nversion: 0\ncases: []\n",
    )
    .unwrap();
    let runner = crate::support::runner(root.to_path_buf(), false);
    let listed = comparator_tests::list(&runner).unwrap();
    assert_eq!(listed["files"][0]["path"], "tools/order.comparator.test.yaml", "{listed}");

    fs::create_dir_all(root.join("elsewhere")).unwrap();
    fs::write(
        root.join("elsewhere/plain.json"),
        r#"{"id": "plain", "renderer": "graph", "extractor": "repository-map"}"#,
    )
    .unwrap();
    std::os::unix::fs::symlink("elsewhere", root.join(".projections")).unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    let error = comparator_tests::list(&runner).unwrap_err();
    assert!(format!("{error:#}").contains("regular directory"), "{error:#}");
}
