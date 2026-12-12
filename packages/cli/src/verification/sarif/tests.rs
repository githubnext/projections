//! The SARIF log against a golden file, `test/fixtures/sarif/golden.sarif.json` (which `test/sarif.test.mjs`
//! validates against the SARIF 2.1.0 schema), and its fingerprints' stability.
//! `PROJECTIONS_UPDATE_GOLDEN=1 cargo test -p projections-cli sarif` rewrites
//! the golden file.

use super::*;
use std::path::Path;

const RULES: &str = "format: projections.rules
version: 0
rules:
  # The UI goes through the API.
  - id: ui-never-uses-db
    description: The UI never depends on the database directly.
    enforcement: required
    never:
      select: {from: ui, to: {name: db}}
    exceptions:
      - {from: ui, to: cache, reason: The cache moves behind the API next.}
      - from: legacy
        to: db
        reason: Legacy reads reports.
      - {from: api, max: 3, reason: Three direct reads remain.}
  - id: packages-have-owners
    description: Every package names its owner.
    enforcement: advisory
    must: {select: {kind: package}, check: has(data.owner)}
  - id: licenses-are-known
    description: Every package's license is known.
    enforcement: required
    must: {select: {kind: package}, check: data.license != ''}
  - id: no-package-cycles
    description: Packages form no cycles.
    enforcement: required
    no-cycles: {select: {kind: depends-on}}
";

const VERSION: &str = "0.0.0-test";

fn violation(keys: Value, message: &str) -> Value {
    let mut violation = keys;
    violation["message"] = json!(message);
    violation["evidence"] = json!({"entities": [], "relationships": []});
    violation
}

/// One rule's result, as the verification document has it.
fn result(rule: &str, level: &str, outcome: &str, enforcement: &str, pointer: &str) -> Value {
    json!({
        "rule": rule, "description": "", "level": level, "outcome": outcome, "enforcement": enforcement,
        "violations": [], "staleExceptions": [], "looseExceptions": [], "movedExceptions": [], "pointer": pointer,
    })
}

fn verification() -> Value {
    let mut uses_db = result("ui-never-uses-db", "required", "violation", "fail", "/rules/0");
    uses_db["description"] = json!("The UI never depends on the database directly.");
    let mut located = violation(json!({"from": "ui", "to": "db"}), "`ui` depends-on `db`.");
    located["location"] = json!({"path": "packages/ui/src/reports.ts", "line": 12});
    let mut rejected = violation(json!({"from": "api", "to": "db"}), "`api` depends-on `db`.");
    rejected["rejectedBy"] = json!({"exception": "/rules/0/exceptions/2", "why": "its budget is spent"});
    let mut excepted = violation(json!({"from": "ui", "to": "cache"}), "`ui` depends-on `cache`.");
    excepted["exception"] = json!("/rules/0/exceptions/0");
    uses_db["violations"] = json!([located, rejected, excepted]);
    uses_db["staleExceptions"] = json!(["/rules/0/exceptions/1"]);
    uses_db["looseExceptions"] = json!(["/rules/0/exceptions/2"]);

    let mut owners = result("packages-have-owners", "advisory", "violation", "warn", "/rules/1");
    owners["description"] = json!("Every package names its owner.");
    owners["violations"] = json!([violation(json!({"entity": "app.Author"}), "`app.Author` names no owner.")]);

    let mut licenses = result("licenses-are-known", "required", "inconclusive", "warn", "/rules/2");
    licenses["missing"] = json!(["package data.license"]);

    let mut cycles = result("no-package-cycles", "required", "error", "fail", "/rules/3");
    cycles["error"] = json!("The selector matches relationships, not entities.");

    json!({
        "format": "projections.verification", "projection": "deps",
        "rules": {"path": "web/.github/projections/deps.rules.yaml"},
        "enforcement": "fail", "results": [uses_db, owners, licenses, cycles],
    })
}

fn sample() -> Value {
    let verification = verification();
    log(
        &[
            Projection::Verified {
                verification: &verification,
                rules: RULES,
            },
            Projection::Unenforceable {
                projection: "api surface".into(),
                path: ".github/projections/api surface.rules.yaml".into(),
                message: "The file has two rules named `x`.".into(),
            },
        ],
        VERSION,
    )
}

/// The log of `deps` with only `results`, its rules file `rules`.
fn only(results: Value, rules: &str) -> Value {
    let mut verification = verification();
    verification["results"] = results;
    log(
        &[Projection::Verified {
            verification: &verification,
            rules,
        }],
        VERSION,
    )
}

#[test]
fn the_log_matches_its_golden_file() {
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("test/fixtures/sarif/golden.sarif.json");
    let actual = format!("{}\n", serde_json::to_string_pretty(&sample()).unwrap());
    if std::env::var_os("PROJECTIONS_UPDATE_GOLDEN").is_some() {
        std::fs::write(&golden, &actual).unwrap();
    }
    let expected = std::fs::read_to_string(&golden).unwrap().replace("\r\n", "\n");
    assert_eq!(actual, expected, "PROJECTIONS_UPDATE_GOLDEN=1 rewrites {}", golden.display());
}

#[test]
fn results_are_unexcepted_violations_and_the_rules_files_problems_at_their_lines() {
    let log = sample();
    let results = log["runs"][0]["results"].as_array().unwrap();
    let summary: Vec<(&str, &str, &str, Option<u64>)> = results
        .iter()
        .map(|result| {
            let location = &result["locations"][0]["physicalLocation"];
            (
                result["ruleId"].as_str().unwrap(),
                result["level"].as_str().unwrap(),
                location["artifactLocation"]["uri"].as_str().unwrap(),
                location["region"]["startLine"].as_u64(),
            )
        })
        .collect();
    let rules = "web/.github/projections/deps.rules.yaml";
    assert_eq!(
        summary,
        [
            // At the code its evidence cites.
            ("deps/ui-never-uses-db", "error", "packages/ui/src/reports.ts", Some(12)),
            // No file cited: at the rule. The excepted violation isn't a result.
            ("deps/ui-never-uses-db", "error", rules, Some(5)),
            ("stale-exception", "error", rules, Some(12)),
            ("loose-exception", "error", rules, Some(15)),
            ("deps/packages-have-owners", "warning", rules, Some(16)),
            ("deps/licenses-are-known", "note", rules, Some(20)),
            ("deps/no-package-cycles", "error", rules, Some(24)),
            ("unenforceable-rules", "error", ".github/projections/api%20surface.rules.yaml", None),
        ]
    );
    assert!(results[1]["message"]["text"].as_str().unwrap().ends_with("its budget is spent."));
    let rules = log["runs"][0]["tool"]["driver"]["rules"].as_array().unwrap();
    assert_eq!(rules[0]["defaultConfiguration"]["level"], "error");
    assert_eq!(rules[0]["properties"]["problem.severity"], "error");
    assert!(rules.iter().all(|rule| rule["properties"].get("security-severity").is_none()));
    for result in results {
        assert_eq!(rules[result["ruleIndex"].as_u64().unwrap() as usize]["id"], result["ruleId"]);
    }
}

fn fingerprint_of(violation: &Value) -> Value {
    let mut uses_db = result("ui-never-uses-db", "required", "violation", "fail", "/rules/0");
    uses_db["violations"] = json!([violation]);
    only(json!([uses_db]), RULES)["runs"][0]["results"][0]["partialFingerprints"].clone()
}

#[test]
fn a_violation_keeps_its_fingerprint_when_its_code_moves_or_is_renamed() {
    let at = |path: &str, line: u64| {
        let mut located = violation(json!({"from": "ui", "to": "db"}), "`ui` depends-on `db`.");
        located["location"] = json!({"path": path, "line": line});
        located
    };
    let original = fingerprint_of(&at("packages/ui/src/reports.ts", 12));
    assert!(original["primaryLocationLineHash"].is_string());
    // Lines added above it, its file renamed, its message reworded, or no file cited at all.
    assert_eq!(fingerprint_of(&at("packages/ui/src/reports.ts", 40)), original);
    assert_eq!(fingerprint_of(&at("packages/web/src/reporting.ts", 3)), original);
    assert_eq!(fingerprint_of(&violation(json!({"from": "ui", "to": "db"}), "Reworded.")), original);
    // Another violation of the rule is another alert.
    assert_ne!(fingerprint_of(&violation(json!({"from": "ui", "to": "cache"}), "")), original);
}

#[test]
fn fingerprints_are_the_same_on_every_platform_and_in_every_key_order() {
    // Pinned: RFC 8785 canonical JSON hashed with SHA-256, independent of map order and platform.
    let keys = identity(&json!({"to": "db", "message": "m", "from": "ui"}));
    assert_eq!(keys, json!({"from": "ui", "to": "db"}));
    assert_eq!(fingerprint("deps/ui-never-uses-db", &keys), "368c226b9d0f7cad27e0eb2bd03330c3");
    // A rules file checked out with CRLF line endings puts a stale exception on the same line, with the same fingerprint.
    let stale = |rules: &str| {
        let mut uses_db = result("ui-never-uses-db", "required", "violation", "fail", "/rules/0");
        uses_db["staleExceptions"] = json!(["/rules/0/exceptions/1"]);
        only(json!([uses_db]), rules)["runs"][0]["results"][0].clone()
    };
    let unix = stale(RULES);
    let windows = stale(&RULES.replace('\n', "\r\n"));
    assert_eq!(unix["partialFingerprints"], windows["partialFingerprints"]);
    assert_eq!(unix["locations"], windows["locations"]);
    // Rewording the exception's reason keeps its fingerprint.
    let reworded = stale(&RULES.replace("Legacy reads reports.", "Legacy still reads reports."));
    assert_eq!(unix["partialFingerprints"], reworded["partialFingerprints"]);
}

#[test]
fn a_run_holds_at_most_code_scannings_limit_and_says_how_many_it_left_out() {
    let mut owners = result("packages-have-owners", "advisory", "violation", "warn", "/rules/1");
    owners["violations"] = (0..MAX_RESULTS + 2)
        .map(|index| violation(json!({"entity": format!("e{index}")}), "m"))
        .collect();
    let log = only(json!([owners]), RULES);
    let run = &log["runs"][0];
    assert_eq!(run["results"].as_array().unwrap().len(), MAX_RESULTS);
    let notice = run["invocations"][0]["toolExecutionNotifications"][0]["message"]["text"]
        .as_str()
        .unwrap();
    assert!(notice.starts_with("2 more results were left out"), "{notice}");
}
