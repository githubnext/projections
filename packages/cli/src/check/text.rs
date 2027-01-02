//! The check report as text.

use crate::diagnostics;
use serde_json::Value;

/// The report as text: one line per check, status first, in words.
pub fn text(report: &Value) -> String {
    let mut text = String::new();
    for projection in report["projections"].as_array().into_iter().flatten() {
        text.push_str(&format!(
            "{} [{}]\n",
            projection["title"].as_str().unwrap_or_default(),
            projection["id"].as_str().unwrap_or_default()
        ));
        for step in projection["steps"].as_array().into_iter().flatten() {
            step_text(&mut text, step);
        }
    }
    let suites = report["suites"].as_array().map(Vec::as_slice).unwrap_or_default();
    if !suites.is_empty() {
        text.push_str("Comparator tests no projection uses\n");
        for step in suites {
            step_text(&mut text, step);
        }
    }
    let moving = report["projections"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|projection| projection["steps"].as_array().into_iter().flatten())
        .any(|step| step.get("moving").is_some());
    if moving {
        text.push_str(MOVING);
    }
    text.push_str(conclusion(report));
    text
}

/// What a `projections check` that runs every step says of the steps that move (deprecations: check-runs-tests).
const MOVING: &str = "A later release narrows projections check to validation, as projections check --static runs now, and the steps marked \"Moves to\" run under projections test; projections check --all keeps this whole run until then.\n";

/// The report's last line: whether everything passed, in the words of the command that made it.
fn conclusion(report: &Value) -> &'static str {
    let tested = report["format"] == "projections.test";
    match (tested, report["ok"] == true) {
        (false, true) => "All checks passed.\n",
        (false, false) => "Some checks failed.\n",
        (true, true) => "All tests passed.\n",
        (true, false) => "Some tests failed.\n",
    }
}

fn step_text(text: &mut String, step: &Value) {
    text.push_str(&format!(
        "  {:<4} {}: {}\n",
        step["status"].as_str().unwrap_or_default(),
        step["title"].as_str().unwrap_or_default(),
        step["message"].as_str().unwrap_or_default()
    ));
    text.push_str(&crate::comparator_tests::text(step));
    for detail in step["details"].as_array().into_iter().flatten() {
        text.push_str(&format!("         - {}\n", detail.as_str().unwrap_or_default()));
    }
    if let Some(rerun) = step["rerun"].as_str() {
        text.push_str(&format!("         Rerun just this: {rerun}\n"));
    }
    if let Some(moving) = step["moving"].as_str() {
        text.push_str(&format!("         Moves to: {moving}\n"));
    }
    let Some(error) = step.get("error") else {
        return;
    };
    for line in diagnostics::text(error).lines().skip(1) {
        text.push_str(&format!("         {line}\n"));
    }
    if let Some(stderr) = error["stderr"].as_str() {
        text.push_str("         stderr:\n");
        for line in stderr.trim_end().lines().rev().take(20).collect::<Vec<_>>().into_iter().rev() {
            text.push_str(&format!("           {line}\n"));
        }
    }
}
