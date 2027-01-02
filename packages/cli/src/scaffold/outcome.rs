//! What `projections init` gives a caller that runs it with `--json`: the `projections.init` document of what it wrote,
//! or, when it writes nothing, a refusal whose `projections.error` code says why (decision 0234).

use serde_json::{Value, json};

use super::Report;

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

/// The `projections.init` document of what `report` wrote: the files, the prompt for a coding agent and `text`, what it
/// prints without `--json`.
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
    document
}
