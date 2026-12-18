//! A built-in extractor's inputs, checked when its definition loads, beyond what the definition schema says.

use super::FieldError;
use anyhow::Result;
use serde_json::Value;

/// Checks a built-in extractor's inputs beyond their shape, as it reads them: its conventions, so an unknown one or an
/// ill-typed hook fails when the definition loads, naming where. `at` is where the extractor is in the definition: ``
/// for its own, `/extractor/upstream/<name>` for an upstream one.
pub(super) fn check(id: &str, inputs: &Value, at: &str) -> Result<()> {
    let Err(mut problems) = projections_extractor_catalog::check_inputs(id, inputs) else {
        return Ok(());
    };
    for problem in &mut problems.0 {
        problem.pointer = format!("{at}{}", problem.pointer);
    }
    let first = problems.0.first().map(|problem| problem.pointer.clone()).unwrap_or_default();
    let message = match problems.0.as_slice() {
        [only] => only.message.clone(),
        _ => problems.to_string(),
    };
    Err(FieldError { pointer: first, message }.into())
}
