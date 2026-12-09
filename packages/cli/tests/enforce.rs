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
    cli_with(root, args, &[])
}

/// The CLI's output, its colour left to the test: none unless `vars` force it.
fn cli_with(root: &Path, args: &[&str], vars: &[(&str, &str)]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_projections"))
        .args(args)
        .current_dir(root)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env_remove("FORCE_COLOR")
        .env_remove("CLICOLOR_FORCE")
        .env_remove("NO_COLOR")
        .envs(vars.iter().copied())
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
    // Piped output is plain; FORCE_COLOR colours it, as it would on a terminal, and NO_COLOR doesn't override that.
    assert!(!text.contains('\x1b'), "{text}");
    for vars in [&[("FORCE_COLOR", "1")][..], &[("CLICOLOR_FORCE", "1"), ("NO_COLOR", "1")]] {
        let coloured = String::from_utf8(cli_with(root, &["enforce", "--trust"], vars).stdout).unwrap();
        assert!(
            coloured.ends_with("Structural verification: \x1b[31mfail\x1b[0m (1 projection)\n"),
            "{vars:?}: {coloured}"
        );
    }
    let refused = String::from_utf8(cli_with(root, &["enforce", "--trust"], &[("NO_COLOR", "1")]).stdout).unwrap();
    assert!(!refused.contains('\x1b'), "{refused}");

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

/// An extraction whose `ui -> db` relationship cites `source` at `line`.
fn cited(source: &str, line: u64) -> Value {
    let mut extraction = extraction(&[("ui", "db")]);
    extraction["relationships"][0]["evidence"] = json!([
        {"kind": "model", "source": "app.Reports"},
        {"kind": "import", "source": source, "location": {"line": line}},
    ]);
    extraction
}

fn sarif(root: &Path, args: &[&str], name: &str) -> (Value, Output) {
    let mut all = args.to_vec();
    all.extend(["--trust", "--sarif", name]);
    let output = cli(root, &all);
    let log = fs::read_to_string(root.join(name)).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&output.stderr)));
    (serde_json::from_str(&log).unwrap(), output)
}

fn location(result: &Value) -> (&str, Option<u64>) {
    let location = &result["locations"][0]["physicalLocation"];
    (
        location["artifactLocation"]["uri"].as_str().unwrap(),
        location["region"]["startLine"].as_u64(),
    )
}

#[test]
fn sarif_puts_each_violation_on_the_code_its_evidence_cites_and_keeps_its_fingerprint_when_the_code_moves() {
    let directory = repository(&[]);
    let root = directory.path();
    fs::create_dir_all(root.join("ui/src")).unwrap();
    fs::write(root.join("ui/src/reports.ts"), "import {query} from 'db'\n").unwrap();
    fs::write(root.join("extraction.json"), cited("ui/src/reports.ts", 1).to_string()).unwrap();

    let (log, output) = sarif(root, &["enforce"], "first.sarif");
    assert_eq!(output.status.code(), Some(1));
    let run = &log["runs"][0];
    assert_eq!(log["version"], "2.1.0");
    assert_eq!(run["tool"]["driver"]["rules"][0]["id"], "deps/ui-never-uses-db");
    assert_eq!(run["tool"]["driver"]["rules"][0]["defaultConfiguration"]["level"], "error");
    let results = run["results"].as_array().unwrap();
    assert_eq!(results.len(), 1, "{log:#}");
    assert_eq!(results[0]["ruleId"], "deps/ui-never-uses-db");
    // The model label isn't a file, so the import is where it is.
    assert_eq!(location(&results[0]), ("ui/src/reports.ts", Some(1)));
    let fingerprint = results[0]["partialFingerprints"].clone();
    // The text says where, too.
    let text = String::from_utf8(cli(root, &["enforce", "--trust"]).stdout).unwrap();
    assert!(text.contains("        at ui/src/reports.ts:1\n"), "{text}");

    // Committed, and the code moved to another file and line: the same alert, as the projection step reports it.
    fs::create_dir_all(root.join("ui/lib")).unwrap();
    fs::rename(root.join("ui/src/reports.ts"), root.join("ui/lib/reporting.ts")).unwrap();
    fs::write(root.join("extraction.json"), cited("./ui/lib/reporting.ts", 7).to_string()).unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Move"]);
    let (log, output) = sarif(root, &["show", "--all", "HEAD"], "moved.sarif");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let result = &log["runs"][0]["results"][0];
    assert_eq!(location(result), ("ui/lib/reporting.ts", Some(7)));
    assert_eq!(result["partialFingerprints"], fingerprint);

    // Excepted, it is no result, and the alert closes.
    let excepted = format!("{RULES}    exceptions:\n      - {{from: ui, to: db, reason: Reports read the database until they move.}}\n");
    fs::write(root.join(".github/projections/deps.rules.yaml"), excepted).unwrap();
    let (log, output) = sarif(root, &["enforce"], "excepted.sarif");
    assert!(output.status.success());
    assert_eq!(log["runs"][0]["results"], json!([]));
}

#[cfg(unix)]
#[test]
fn a_violation_cited_through_a_symlink_is_at_the_file_it_links_to_in_the_working_tree_and_in_a_commit() {
    let directory = repository(&[]);
    let root = directory.path();
    fs::create_dir_all(root.join("ui/src")).unwrap();
    fs::write(root.join("ui/src/reports.ts"), "import {query} from 'db'\n").unwrap();
    std::os::unix::fs::symlink("src", root.join("ui/current")).unwrap();
    fs::write(root.join("extraction.json"), cited("ui/current/reports.ts", 1).to_string()).unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Link"]);
    for (revision, name) in [("working-tree", "tree.sarif"), ("HEAD", "commit.sarif")] {
        let (log, _) = sarif(root, &["enforce", revision], name);
        assert_eq!(
            location(&log["runs"][0]["results"][0]),
            ("ui/src/reports.ts", Some(1)),
            "{revision}"
        );
    }
}

#[cfg(unix)]
#[test]
fn symlinks_resolve_as_the_file_system_does_before_a_later_parent_and_never_leave_the_repository() {
    let directory = repository(&[]);
    let root = directory.path();
    fs::create_dir_all(root.join("real/deep")).unwrap();
    // Git keeps a directory only with a file in it.
    fs::write(root.join("real/deep/index.ts"), "\n").unwrap();
    fs::write(root.join("real/report.ts"), "import {query} from 'db'\n").unwrap();
    fs::write(root.join("report.ts"), "// Not this one.\n").unwrap();
    // `alias/..` is `real`, not the root: the link is followed first.
    std::os::unix::fs::symlink("real/deep", root.join("alias")).unwrap();
    fs::write(root.join("extraction.json"), cited("alias/../report.ts", 1).to_string()).unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Alias"]);
    for (revision, name) in [("working-tree", "tree.sarif"), ("HEAD", "commit.sarif")] {
        let (log, _) = sarif(root, &["enforce", revision], name);
        assert_eq!(location(&log["runs"][0]["results"][0]), ("real/report.ts", Some(1)), "{revision}");
    }

    // The working tree as it is, not as the index has it: a file replaced by a link, unstaged, is followed.
    fs::remove_file(root.join("report.ts")).unwrap();
    std::os::unix::fs::symlink("real/report.ts", root.join("report.ts")).unwrap();
    fs::write(root.join("extraction.json"), cited("report.ts", 1).to_string()).unwrap();
    let (log, _) = sarif(root, &["enforce"], "swapped.sarif");
    assert_eq!(location(&log["runs"][0]["results"][0]), ("real/report.ts", Some(1)));

    // A link out of the repository locates nothing: the violation is at its rule.
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.ts"), "\n").unwrap();
    std::os::unix::fs::symlink(outside.path(), root.join("out")).unwrap();
    fs::write(root.join("extraction.json"), cited("out/secret.ts", 1).to_string()).unwrap();
    let (log, _) = sarif(root, &["enforce"], "outside.sarif");
    assert_eq!(
        location(&log["runs"][0]["results"][0]),
        (".github/projections/deps.rules.yaml", Some(8))
    );
}

#[test]
fn rules_that_cant_be_read_are_reported_at_their_file_and_the_other_projections_still_enforced() {
    let directory = repository(&[("ui", "db")]);
    let root = directory.path();
    fs::write(
        root.join(".github/projections/other.json"),
        json!({"id": "other", "renderer": "graph", "extractor": {"command": ["node", "extract.mjs"]}}).to_string(),
    )
    .unwrap();
    fs::write(root.join(".github/projections/other.rules.yaml"), RULES).unwrap();
    fs::write(root.join(".github/projections/other.rules.yml"), RULES).unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Two rules files"]);
    for (args, name) in [(&["enforce"][..], "enforce.sarif"), (&["show", "--all", "HEAD"][..], "batch.sarif")] {
        let (log, _) = sarif(root, args, name);
        let results = log["runs"][0]["results"].as_array().unwrap();
        let summary: Vec<(&str, &str)> = results
            .iter()
            .map(|result| (result["ruleId"].as_str().unwrap(), location(result).0))
            .collect();
        assert_eq!(
            summary,
            [
                ("deps/ui-never-uses-db", ".github/projections/deps.rules.yaml"),
                ("unenforceable-rules", ".github/projections/other.rules.yaml"),
            ],
            "{args:?}"
        );
        assert!(results[1]["message"]["text"].as_str().unwrap().contains("more than one rules"));
    }
}

#[cfg(unix)]
#[test]
fn a_parent_after_a_missing_directory_a_file_or_a_dangling_link_locates_nothing() {
    let directory = repository(&[]);
    let root = directory.path();
    fs::write(root.join("report.ts"), "import {query} from 'db'\n").unwrap();
    fs::write(root.join("plain"), "\n").unwrap();
    std::os::unix::fs::symlink("nowhere", root.join("dangle")).unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Paths"]);
    for source in ["missing/../report.ts", "plain/../report.ts", "dangle/../report.ts"] {
        fs::write(root.join("extraction.json"), cited(source, 1).to_string()).unwrap();
        git(root, &["commit", "--quiet", "-am", source]);
        for revision in ["working-tree", "HEAD"] {
            let name = format!("{}-{revision}.sarif", source.split('/').next().unwrap());
            let (log, _) = sarif(root, &["enforce", revision], &name);
            // At its rule, not at the unrelated root `report.ts`.
            assert_eq!(
                location(&log["runs"][0]["results"][0]),
                (".github/projections/deps.rules.yaml", Some(8)),
                "{source} at {revision}"
            );
        }
    }
}
