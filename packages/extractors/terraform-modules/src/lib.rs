//! Terraform modules as their code declares them, read from `.tf` files.
//!
//! Every directory with `.tf` files is a module: the root, `modules/*`,
//! examples and wrappers alike. A module's resources, data sources, module
//! calls, variables, outputs and locals are entities, joined by the references
//! its expressions make. Nothing runs: no Terraform, no providers, no network;
//! the files are parsed with `hcl-edit`. This is what the code declares, not
//! what a plan would change (that is `terraform-infrastructure`). See
//! `docs/models/infrastructure-model.md`.

mod configuration;
mod expressions;
mod graph;
mod references;
mod values;

use anyhow::Result;
use projections_extractor_sdk::{Access, Context, Descriptor, Determinism, Trust, globs};
use serde_json::{Value, json};

pub use configuration::configures_root;

pub const ID: &str = "terraform-modules";

/// The vocabulary every extraction declares, defined in `docs/models/infrastructure-model.md`.
pub const VOCABULARY: &str = "infrastructure/v0";

/// Files never read: modules `terraform init` downloaded.
const DEFAULT_EXCLUDES: [&str; 1] = ["**/.terraform/**"];

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Terraform modules",
        description: "Resources, data sources, module calls, variables, outputs and locals that a repository's Terraform modules declare, and the references between them, read from .tf files without a plan",
        schema: "architecture/v0",
        renderer: "infrastructure",
        trust: Trust::None,
        access: Access::Files,
        determinism: Determinism::Pure,
        inputs: json!({
            "include":"Array of globs selecting .tf files to read; default every .tf file. Each directory with a selected file is a module",
            "exclude":"Array of globs to skip, in addition to .terraform directories"
        }),
        template_inputs: None,
        template_execution: None,
        // Explore proposes it only when no directory is a root configuration a plan can run in.
        detects: &["*.tf", "**/*.tf"],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let include = globs(inputs, &["include"]);
    if include.is_empty() { under(".", &["**/*.tf"]) } else { include }
}

pub fn collect(cx: &Context) -> Result<Value> {
    let inputs = &cx.definition()["inputs"];
    let include = globs(inputs.get("include").filter(|value| !value.is_null()), "inputs.include")?;
    let mut exclude = globs(inputs.get("exclude").filter(|value| !value.is_null()), "inputs.exclude")?;
    exclude.extend(globs(Some(&json!(DEFAULT_EXCLUDES)), "default excludes")?);
    let files: Vec<&str> = cx
        .files()?
        .iter()
        .map(String::as_str)
        .filter(|file| file.ends_with(".tf"))
        .filter(|file| include.is_empty() || include.iter().any(|glob| glob.is_match(file)))
        .filter(|file| !exclude.iter().any(|glob| glob.is_match(file)))
        .collect();
    let configuration = configuration::read(&files, |file| cx.read_source(file))?;
    let mut extraction = graph::graph(&configuration);
    extraction["vocabularies"] = json!([VOCABULARY]);
    // The repository is what it describes, so it is always present.
    extraction["presence"] = json!("present");
    Ok(extraction)
}

#[cfg(test)]
mod tests;
