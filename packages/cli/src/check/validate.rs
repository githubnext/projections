//! `projections check --static`: validation only (decision 0225). It runs no test case, extractor, build or browser:
//! the definition, a supplied extraction (`--from`) and the rules over it, that rules and comparator files load, and the
//! renderer's bundle, package and diff mode. And, for a `check` that still runs every step, the `projections test`
//! command each step that moves is run by.

use super::{
    churn::churn_step,
    projection::Checker,
    renderer::{comparator_step, diff_step, renderer_package_step, renderer_step},
};
use anyhow::Result;
use serde_json::{Value, json};
use std::path::Path;

impl Checker<'_> {
    /// The validation steps after the definition's.
    pub(super) fn validate(&self, id: &str, definition: &Value, steps: &mut Vec<Value>) -> Result<()> {
        let extraction = match &self.options.from {
            Some(_) => self.extract(id, steps)?,
            None => None,
        };
        if let Some(step) = extraction.as_ref().and_then(|document| churn_step(definition, document)) {
            steps.push(step);
        }
        steps.extend(super::rules::static_steps(self.runner, id, extraction.as_ref()));
        steps.extend(comparator_step(&self.root, definition));
        let (renderer, bundle) = renderer_step(&self.root, definition, false);
        let renderer_failed = renderer["status"] == "fail";
        steps.push(renderer);
        steps.extend(renderer_package_step(&self.root, definition));
        if !renderer_failed && let Some(modes) = diff_step(definition, bundle.as_deref()) {
            steps.push(modes);
        }
        Ok(())
    }
}

/// Notes on `step`, of a `projections check` that runs every step, the command that runs it once `check` only validates
/// (`moving`), when it's a step that moves (deprecations: check-runs-tests).
pub(super) struct Moving<'a> {
    pub(super) root: &'a Path,
    pub(super) id: &'a str,
    pub(super) definition: &'a Value,
    /// It checks a supplied extraction (`--from`).
    pub(super) supplied: bool,
    /// The commit `--parity` compares with CI's artifact.
    pub(super) parity: Option<&'a str>,
    /// The execution options the check was given, as words, which the commands keep.
    pub(super) execution: &'a [String],
}

pub(super) fn note_moving(step: &mut Value, moving: &Moving<'_>) {
    let Moving {
        root,
        id,
        definition,
        supplied,
        parity,
        execution,
    } = *moving;
    let options: String = execution
        .iter()
        .map(|word| format!(" {}", super::render::shell_word(word)))
        .collect();
    let kind = match step["id"].as_str().unwrap_or_default() {
        "comparator-tests" => "comparators",
        "rule-tests" => "rules",
        // A supplied extraction is judged, and its rules enforced, by check --static too.
        "extract" | "data" | "rules" if supplied => return,
        "extract" | "determinism" | "scope" | "own-files" | "data" | "compare" | "parity" | "rules" => "extractors",
        "renderer" if !builds(root, definition) => return,
        "renderer" | "render" => "renderers",
        "png" => {
            let from = if supplied { " --from FILE" } else { "" };
            step["moving"] = json!(format!("projections show -p {id}{from} --png FILE{options}"));
            return;
        }
        _ => return,
    };
    let from = if supplied && kind == "renderers" { " --from FILE" } else { "" };
    let parity = match (step["id"].as_str(), parity) {
        (Some("parity"), Some(revision)) => format!(" --parity {}", super::render::shell_word(revision)),
        _ => String::new(),
    };
    step["moving"] = json!(format!("projections test {kind} -p {id}{from}{parity}{options}"));
}

/// Whether `projections check` builds the definition's renderer: a renderer package that declares a build.
fn builds(root: &Path, definition: &Value) -> bool {
    use crate::renderer_source::{Location, SOURCE_FILE, join, location, parse_bytes};
    let Ok(Some(Location::Package(package))) = location(definition) else {
        return false;
    };
    super::renderer::read_below(root, &join(&package, SOURCE_FILE), crate::renderer_source::MAX_SOURCE_BYTES)
        .ok()
        .and_then(|bytes| parse_bytes(&bytes).ok())
        .is_some_and(|source| source.build.is_some())
}
