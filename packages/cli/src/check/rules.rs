//! A projection's structural rules in its check: their tests, enforcing them on the working tree's extraction, and
//! (`--static`) checking that its rules file loads.

use super::{failed, step};
use crate::runtime::{self, Runner, Verify};
use serde_json::{Value, json};

const TESTS: (&str, &str) = ("rule-tests", "Rule tests");
const RULES: (&str, &str) = ("rules", "Structural rules");
const FILE: (&str, &str) = ("rules-file", "Rules file");

/// Which of a projection's rules steps run.
pub(super) struct Parts {
    /// The rule tests (`projections test rules`).
    pub(super) tests: bool,
    /// Enforcing the rules on the extraction (`projections test extractors`).
    pub(super) enforce: bool,
}

/// The rule tests and structural rules steps of a projection with a rules file, as `parts` selects; none without one.
pub(super) fn steps(runner: &Runner, id: &str, extraction: Option<&Value>, parts: Parts, narrowed: Option<&str>) -> Vec<Value> {
    if !parts.tests && !parts.enforce {
        return Vec::new();
    }
    // Enforcing alone never reads the tests, so a tests file that can't be read doesn't stop it.
    let read = if parts.tests {
        runner.rules_source("working-tree", id)
    } else {
        runner.rules_alone("working-tree", id)
    };
    let source = match read {
        Ok(Some(source)) => source,
        Ok(None) => return Vec::new(),
        Err(error) => {
            let mut value = failed(RULES.0, RULES.1, &error);
            value["problems"] = json!(crate::rules_api::unenforceable(&error, &unreadable(&error), &[]));
            return vec![value];
        }
    };
    let mut steps = Vec::new();
    if parts.tests {
        steps.push(match narrowed {
            Some(reason) => step(TESTS.0, TESTS.1, "skip", reason),
            None => tests(&source),
        });
    }
    if parts.enforce {
        steps.push(match narrowed {
            Some(reason) => step(RULES.0, RULES.1, "skip", reason),
            None => enforce(runner, id, &source, extraction),
        });
    }
    steps
}

/// The rules or rule tests file an [`runtime::UnreadableRules`] can't read: the tests file when the failure names it,
/// else the rules file, so a problem is placed at the file to fix.
fn unreadable(error: &anyhow::Error) -> String {
    let rules = runtime::UnreadableRules::path(error).unwrap_or_default();
    let tests = crate::layout::tests_for_rules(rules);
    // A tests file may have the other extension than its rules file's (`rules.yaml` beside `rules.test.yml`).
    let stem = tests.trim_end_matches(".yaml").trim_end_matches(".yml");
    let said = format!("{error:#}");
    [format!("{stem}.yaml"), format!("{stem}.yml")]
        .into_iter()
        .find(|tests| said.contains(tests.as_str()))
        .unwrap_or_else(|| rules.to_owned())
}

/// `projections check --static`'s rules steps for a projection with a rules file: that the rules file, and its tests file,
/// load and type-check without running a case, then, with a supplied extraction (`--from`), enforcing the rules on it.
/// None without a rules file.
pub(super) fn static_steps(runner: &Runner, id: &str, extraction: Option<&Value>) -> Vec<Value> {
    let source = match runner.rules_source("working-tree", id) {
        Ok(Some(source)) => source,
        Ok(None) => return Vec::new(),
        Err(error) => {
            // A rules or tests file that can't be read fails validation, at its file.
            let mut value = failed(FILE.0, FILE.1, &error);
            let path = unreadable(&error);
            value["problems"] = json!(crate::rules_api::unenforceable(&error, &path, &[]));
            value["file"] = json!(path);
            return vec![value];
        }
    };
    let validation = validated(&source);
    let valid = validation["status"] == "pass";
    let mut steps = vec![validation];
    // A supplied extraction is judged by rules that load.
    if valid && let Some(document) = extraction {
        steps.push(enforce(runner, id, &source, Some(document)));
    }
    steps
}

/// Whether the rules file, and its tests file when it has one, load and type-check, running none of their cases.
fn validated(source: &runtime::RulesSource) -> Value {
    let Err(error) = source.check() else {
        let message = match &source.tests {
            Some((tests, _)) => format!("{} and {tests} are valid", source.path),
            None => format!("{} is valid", source.path),
        };
        let mut value = step(FILE.0, FILE.1, "pass", message);
        value["file"] = json!(source.path);
        return value;
    };
    let mut value = failed(FILE.0, FILE.1, &error);
    let mut texts = vec![(source.path.as_str(), source.text.as_str())];
    texts.extend(source.tests.as_ref().map(|(path, text)| (path.as_str(), text.as_str())));
    value["problems"] = json!(crate::rules_api::unenforceable(&error, &source.path, &texts));
    value["file"] = json!(source.path);
    value
}

fn tests(source: &runtime::RulesSource) -> Value {
    let report = match runtime::test_rules(source, None) {
        Ok(Some(report)) => report,
        Ok(None) => {
            let path = crate::layout::tests_for_rules(&source.path);
            let mut value = step(
                TESTS.0,
                TESTS.1,
                "warn",
                format!("No rule tests: write {path}, with a case for each rule that fires and one that conforms"),
            );
            value["file"] = json!(path);
            return value;
        }
        Err(error) => {
            let mut value = failed(TESTS.0, TESTS.1, &error);
            // A rules file that doesn't load is the rules step's problem; a tests file that doesn't is this one's.
            if let Some((path, text)) = source
                .tests
                .as_ref()
                .filter(|(path, _)| runtime::InvalidRules::of(&error).is_some_and(|invalid| &invalid.path == path))
            {
                value["problems"] = json!(crate::rules_api::unenforceable(&error, path, &[(path.as_str(), text.as_str())]));
            }
            return value;
        }
    };
    let cases = report["cases"].as_array().map_or(0, Vec::len);
    let mut details: Vec<String> = Vec::new();
    for case in report["cases"].as_array().into_iter().flatten() {
        for failure in case["failures"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            details.push(format!("{}: {failure}", case["name"].as_str().unwrap_or_default()));
        }
    }
    for rule in report["rules"].as_array().into_iter().flatten() {
        for problem in rule["problems"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            details.push(format!("{}: {problem}", rule["rule"].as_str().unwrap_or_default()));
        }
    }
    let mut value = if report["ok"] == true {
        step(
            TESTS.0,
            TESTS.1,
            "pass",
            format!("{cases} cases pass, and every rule fires and has a conforming witness"),
        )
    } else {
        step(TESTS.0, TESTS.1, "fail", format!("{} problems in {cases} cases", details.len()))
    };
    if !details.is_empty() {
        value["details"] = json!(details);
    }
    value["file"] = json!(source.tests.as_ref().map(|(path, _)| path.clone()));
    value
}

fn enforce(runner: &Runner, id: &str, source: &runtime::RulesSource, extraction: Option<&Value>) -> Value {
    let Some(document) = extraction else {
        return step(RULES.0, RULES.1, "skip", "Nothing extracted to judge");
    };
    let mut verification = match runtime::verify(id, source, document, Verify::default()) {
        Ok(verification) => verification,
        Err(error) => {
            let mut value = failed(RULES.0, RULES.1, &error);
            value["problems"] = json!(crate::rules_api::unenforceable(
                &error,
                &source.path,
                &[(source.path.as_str(), source.text.as_str())]
            ));
            return value;
        }
    };
    // Each violation at the code its evidence cites, for an editor's problems; a file that can't be read leaves none.
    let _ = runner.locate(document, &mut verification);
    let results = verification["results"].as_array().map(Vec::as_slice).unwrap_or_default();
    let count = |enforcement: &str| results.iter().filter(|result| result["enforcement"] == enforcement).count();
    let enforcement = verification["enforcement"].as_str().unwrap_or("fail");
    let message = format!(
        "{} rules: {} pass, {} warn, {} fail (projections enforce -p {id} explains each)",
        results.len(),
        count("pass"),
        count("warn"),
        count("fail")
    );
    let details: Vec<String> = crate::verification::verification(&verification)
        .lines()
        .skip(1)
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.starts_with('✓') && !line.starts_with('·'))
        .collect();
    let mut value = step(RULES.0, RULES.1, enforcement, message);
    if !details.is_empty() {
        value["details"] = json!(details);
    }
    value["problems"] = json!(crate::verification::sarif::problems(&verification, &source.text));
    value["verification"] = verification;
    value
}
