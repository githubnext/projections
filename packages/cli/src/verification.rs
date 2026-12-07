//! Text for structural verification: a `projections.enforce` document, and a
//! verification document as one projection's part of it, unexcepted violations
//! first, as a person reading a failed step needs them.

use serde_json::Value;

fn mark(enforcement: &str) -> &'static str {
    match enforcement {
        "pass" => "✓",
        "warn" => "!",
        _ => "✗",
    }
}

fn count(value: &Value) -> usize {
    value.as_array().map_or(0, Vec::len)
}

/// One projection's verification, as text.
pub fn verification(document: &Value) -> String {
    let mut text = format!(
        "{} {} ({}): {}\n",
        mark(document["enforcement"].as_str().unwrap_or("fail")),
        document["projection"].as_str().unwrap_or_default(),
        document["rules"]["path"].as_str().unwrap_or_default(),
        document["enforcement"].as_str().unwrap_or_default()
    );
    if let Some(message) = document["exceptions"]["message"].as_str() {
        text.push_str(&format!("  ! {message}\n"));
    }
    if document["extraction"]["canonicalInputs"] == false {
        text.push_str("  Note: the extraction wasn't made with the definition's own inputs, so no exception is found stale or loose.\n");
    }
    for (name, selector) in document["selectors"].as_object().into_iter().flatten() {
        for glob in selector["unmatchedGlobs"].as_array().into_iter().flatten() {
            text.push_str(&format!(
                "  ! Selector `{name}`: `{}` {} matched nothing.\n",
                glob["field"].as_str().unwrap_or_default(),
                glob["glob"].as_str().unwrap_or_default()
            ));
        }
    }
    for result in document["results"].as_array().into_iter().flatten() {
        text.push_str(&rule(result));
    }
    text
}

fn rule(result: &Value) -> String {
    let violations = result["violations"].as_array().map(Vec::as_slice).unwrap_or_default();
    let mut summary = format!(
        "  {} {} [{}] {}",
        mark(result["enforcement"].as_str().unwrap_or("fail")),
        result["rule"].as_str().unwrap_or_default(),
        result["level"].as_str().unwrap_or_default(),
        result["outcome"].as_str().unwrap_or_default()
    );
    match result["outcome"].as_str() {
        Some("violation") => summary.push_str(&format!(
            ": {} unexcepted, {} excepted of {} selected",
            result["unexcepted"], result["excepted"], result["selected"]
        )),
        Some("error") => summary.push_str(&format!(": {}", result["error"].as_str().unwrap_or_default())),
        Some("inconclusive") => summary.push_str(&format!(
            ": {}",
            result["missing"]
                .as_array()
                .map(|missing| missing.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("; "))
                .unwrap_or_default()
        )),
        _ => summary.push_str(&format!(" ({} selected)", result["selected"])),
    }
    let mut text = format!("{summary}\n");
    let unexcepted = if result["enforcement"] == "fail" { "✗" } else { "!" };
    for violation in violations.iter().filter(|violation| violation.get("exception").is_none()) {
        text.push_str(&format!(
            "      {unexcepted} {}\n",
            violation["message"].as_str().unwrap_or_default()
        ));
        if let Some(rejected) = violation.get("rejectedBy") {
            text.push_str(&format!(
                "        The entry at {} matches but doesn't accept it: {}.\n",
                rejected["exception"].as_str().unwrap_or_default(),
                rejected["why"].as_str().unwrap_or_default()
            ));
        }
    }
    for pointer in result["staleExceptions"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        let moved = result["movedExceptions"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|entry| entry["exception"] == pointer);
        match moved {
            Some(entry) => text.push_str(&format!(
                "      ✗ The exception at {pointer} names items the extraction declares renamed ({}); projections enforce --record moves it, keeping its reason.\n",
                entry["renames"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .map(|(old, new)| format!("{old} → {}", new.as_str().unwrap_or_default()))
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
            None => text.push_str(&format!(
                "      ✗ The exception at {pointer} matches no violation: the debt it recorded is gone, so remove it (projections enforce --record).\n"
            )),
        }
    }
    for pointer in result["looseExceptions"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        text.push_str(&format!(
            "      ✗ The budget at {pointer} is above the violations it covers: lower it (projections enforce --record).\n"
        ));
    }
    let excepted = violations.iter().filter(|violation| violation.get("exception").is_some()).count();
    if excepted > 0 && count(&result["violations"]) > 0 {
        for violation in violations.iter().filter(|violation| violation.get("exception").is_some()) {
            text.push_str(&format!(
                "      · {} (excepted at {})\n",
                violation["message"].as_str().unwrap_or_default(),
                violation["exception"].as_str().unwrap_or_default()
            ));
        }
    }
    text
}

/// A batch result's verification (`show --all`), or why its rules couldn't be enforced, as text.
pub fn batch_item(result: &Value) -> String {
    let mut text = result.get("verification").map(verification).unwrap_or_default();
    for diagnostic in result["verificationDiagnostics"].as_array().into_iter().flatten() {
        text.push_str(&format!(
            "Structural rules couldn't be enforced: {}\n",
            diagnostic["message"].as_str().unwrap_or_default()
        ));
    }
    text
}

/// A `projections.enforce` document, as text.
pub fn enforce(document: &Value) -> String {
    let mut text = String::new();
    for projection in document["projections"].as_array().into_iter().flatten() {
        if let Some(error) = projection.get("error") {
            text.push_str(&format!(
                "✗ {}: {}\n",
                projection["projection"].as_str().unwrap_or_default(),
                error["message"].as_str().unwrap_or_default()
            ));
        } else {
            text.push_str(&verification(projection));
        }
    }
    let projections = count(&document["projections"]);
    text.push_str(&format!(
        "\nStructural verification: {} ({projections} projection{})\n",
        document["enforcement"].as_str().unwrap_or_default(),
        if projections == 1 { "" } else { "s" }
    ));
    text
}
