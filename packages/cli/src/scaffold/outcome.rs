//! What `projections init` gives a caller that runs it with `--json`: the `projections.init` document of what it wrote,
//! or, when it writes nothing, a refusal whose `projections.error` code says why (decision 0234).

use serde_json::{Value, json};

use super::Report;
use crate::skill::install::{Action, Installed, Placement};

/// Why `projections init` wrote nothing, as the `projections.error` code a caller branches on names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The projection, or files it would write, already exist (`PROJECTION_EXISTS`).
    Exists,
    /// A starter extractor needs a language, which nothing at the project's root says (`LANGUAGE_REQUIRED`).
    LanguageRequired,
}

impl Refusal {
    /// Its `projections.error` code.
    pub fn code(self) -> &'static str {
        match self {
            Refusal::Exists => "PROJECTION_EXISTS",
            Refusal::LanguageRequired => "LANGUAGE_REQUIRED",
        }
    }
}

/// `projections init` refusing to write: why ([`Refusal`]), and the message that says so.
#[derive(Debug)]
pub struct InitRefused {
    pub refusal: Refusal,
    message: String,
}

impl InitRefused {
    pub(super) fn error(refusal: Refusal, message: String) -> anyhow::Error {
        Self { refusal, message }.into()
    }
}

impl std::fmt::Display for InitRefused {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for InitRefused {}

/// The `projections.init` document of what `report` wrote: the files, where the agent skill went, the prompt for a coding
/// agent and `text`, what it prints without `--json`.
pub fn init_document(report: &Report, prompt: &str, text: &str) -> Value {
    let mut document = json!({
        "format": "projections.init",
        "version": 0,
        "created": report.created,
        "updated": report.updated,
        "kept": report.kept,
        "prompt": prompt,
        "text": text,
    });
    if let Some(renderer) = &report.renderer {
        document["renderer"] = json!(renderer);
    }
    if let Some(skill) = &report.skill {
        document["skill"] = skill_document(skill);
    }
    document
}

/// Where the agent skill went: the skills directory, each place it is and what init did there, and its notes.
fn skill_document(installed: &Installed) -> Value {
    let placements: Vec<Value> = installed.placements.iter().map(placement).collect();
    json!({"directory": installed.directory, "placements": placements, "notes": installed.notes})
}

/// One place the skill is: its path, what init did there (with why it kept it, or the link's target) and who reads it.
fn placement(placement: &Placement) -> Value {
    let mut entry = json!({"path": placement.path, "agents": placement.agents});
    let (action, detail) = match &placement.action {
        Action::Created => ("created", None),
        Action::Updated => ("updated", None),
        Action::Unchanged => ("unchanged", None),
        Action::Kept(reason) => ("kept", Some(("reason", reason))),
        Action::Linked(target) => ("linked", Some(("target", target))),
        Action::Removed => ("removed", None),
    };
    entry["action"] = json!(action);
    if let Some((key, value)) = detail {
        entry[key] = json!(value);
    }
    entry
}
