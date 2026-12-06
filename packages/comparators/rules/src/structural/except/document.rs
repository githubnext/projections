//! The verification document's evaluated part: every rule's result and the document's enforcement.

use super::{Options, result};
use crate::structural::evaluate::{Completeness, Subject};
use crate::structural::model::{Body, Reach, Recorded, Rule, RulesFile};
use serde_json::{Value, json};

/// Enforces every rule of a file against one extraction: the verification
/// document's evaluated part (`selectors`, `enforcement` and `results`).
pub fn enforce(file: &RulesFile, extraction: &Value, completeness: Completeness, options: Options) -> Value {
    let declared = completeness.declared;
    let subject = Subject::new(file, extraction, completeness);
    // Exceptions recorded against another extractor or identity version may name other items by the same IDs.
    let current = match (&file.recorded_with, &options.extractor) {
        (Some(recorded), Some(extractor)) => recorded == extractor,
        _ => true,
    };
    let results: Vec<Value> = file
        .rules
        .iter()
        .map(|rule| result(&subject, rule, subject.evaluate(rule), &options, current))
        .collect();
    let excepting = file.rules.iter().any(|rule| !rule.exceptions.is_empty());
    let enforcement = if results
        .iter()
        .any(|result| result["enforcement"] == "fail" || result["outcome"] == "error")
    {
        "fail"
    } else if results.iter().any(|result| result["enforcement"] == "warn") || (excepting && !current) {
        "warn"
    } else {
        "pass"
    };
    json!({
        "completenessDeclared": declared,
        "exceptions": exceptions_state(file, &options, current),
        "selectors": subject.selector_counts(),
        "enforcement": enforcement,
        "results": results,
    })
}

fn recorded(recorded: &Option<Recorded>) -> Value {
    match recorded {
        Some(Recorded { extractor, version }) => json!({"extractor": extractor, "version": version}),
        None => Value::Null,
    }
}

/// Whether the file's exceptions were recorded against the extractor and identity version that made the extraction.
fn exceptions_state(file: &RulesFile, options: &Options, current: bool) -> Value {
    let mut state = json!({
        "current": current,
        "recordedWith": recorded(&file.recorded_with),
        "extractor": recorded(&options.extractor),
    });
    if !current {
        state["message"] = json!(format!(
            "The exceptions were recorded against {}, and this extraction was made by {}, whose IDs may name items differently. Observed violations are enforced, but no exception is found stale or loose; re-record them with `projections enforce --record`.",
            describe(&file.recorded_with),
            describe(&options.extractor)
        ));
    }
    state
}

fn describe(recorded: &Option<Recorded>) -> String {
    match recorded {
        Some(Recorded { extractor, version }) => format!("`{extractor}` identity version {version}"),
        None => "an unknown extractor".into(),
    }
}

/// Whether a rule takes exceptions at all.
pub fn takes_exceptions(rule: &Rule) -> bool {
    !matches!(
        rule.body,
        Body::Never {
            reach: Reach::Transitive,
            ..
        }
    )
}
