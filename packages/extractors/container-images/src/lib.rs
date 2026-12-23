//! Container images: the build stages a repository's Containerfiles and Dockerfiles declare, the images they start
//! from and how each is pinned, the files they download and whether a checksum checks them, and the packages they
//! install, read statically as `architecture/v0`.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md): everything it extracts is the public
//! `projections-extractor-containerfile` library, and its extraction is that library's default composition,
//! `collect(cx, defaults)`, as a custom extractor that composes its own conventions on top runs it. This crate only
//! describes it.

use anyhow::Result;
use projections_extractor_containerfile::{DEFAULT_PATHS, collect as compose, defaults};
use projections_extractor_sdk::{Access, Context, Descriptor, Determinism, Program, Trust};
use serde_json::{Value, json};

pub const ID: &str = "container-images";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Container images",
        description: "The build stages a repository's Containerfiles and Dockerfiles declare: the base image each starts from and how it is pinned, the files they download and whether a checksum checks them, and the packages they install",
        schema: "architecture/v0",
        renderer: "architecture",
        trust: Trust::None,
        access: Access::Files,
        determinism: Determinism::Pure,
        inputs: json!({
            "paths": "Array of globs selecting the Containerfiles to read; default every Dockerfile, Dockerfile.*, *.Dockerfile, *.dockerfile, Containerfile and Containerfile.*",
            "exclude": "Array of globs to skip",
            "approvedRegistries": "Array of registry hosts base images may come from (docker.io for images that name none); default none, which marks nothing. With it, each image's data.approvedRegistry says whether its registry is one of them; one whose registry a variable without a default decides never is"
        }),
        template_inputs: None,
        template_execution: None,
        detects: &DEFAULT_PATHS,
    }
}

/// It only reads files.
pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// It runs no programs.
pub fn programs(_inputs: &Value) -> Vec<Program> {
    vec![]
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let hints = globs(inputs, &["paths"]);
    if hints.is_empty() { under(".", &DEFAULT_PATHS) } else { hints }
}

/// The default pipeline of the `containerfile` library's stages.
pub fn collect(cx: &Context) -> Result<Value> {
    compose(cx, defaults)
}
