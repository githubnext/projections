//! The job graph a GitHub Actions workflow declares: the default composition of the
//! [`projections_extractor_github_actions`] library's passes.

use anyhow::Result;
use projections_extractor_github_actions::{defaults, extract};
use projections_extractor_sdk::{Context, Descriptor, Trust};
use serde_json::{Value, json};

pub const ID: &str = "github-actions-jobs";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "GitHub Actions jobs",
        description: "Triggers, jobs, needs and matrices declared by a GitHub Actions workflow",
        schema: "dag/v0",
        renderer: "github-actions",
        trust: Trust::None,
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({"workflowPath":"GitHub Actions workflow path"}),
        template_inputs: Some(json!({"workflowPath":".github/workflows/ci.yml"})),
        template_execution: None,
        detects: &[".github/workflows/*.yml", ".github/workflows/*.yaml"],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    named_or(inputs, &["workflowPath"], under(".", &[".github/workflows/**"]))
}

pub fn collect(cx: &Context) -> Result<Value> {
    extract(cx, defaults())
}
