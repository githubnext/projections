//! The gems a Bundler project locks: `Gemfile.lock` (or `gems.locked`) read
//! from the revision's files, with no Ruby, no Bundler and no network.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md): everything it extracts is the public
//! `projections-extractor-bundler` library, and its extraction is that library's default composition,
//! `extract(cx, defaults)`, as a custom extractor that composes its own conventions on top runs it. This crate only
//! describes it.

use anyhow::Result;
use projections_extractor_bundler::{defaults, extract};
use projections_extractor_sdk::{Context, Descriptor};
use serde_json::{Value, json};

pub const ID: &str = "bundler-dependencies";
/// Whether it may run ecosystem tools or repository code with some inputs, which the catalog publishes as its `trust`.
pub const MAY_RUN_TOOLS: bool = false;

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Bundler dependencies",
        description: "The gems a Gemfile.lock locks, what each depends on and which the Gemfile declares; for a gem that tracks no lockfile, what its gemspec declares",
        schema: "graph/v0",
        renderer: "dependencies",
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({
            "lockfile": "Repository-relative Gemfile.lock or gems.locked; default Gemfile.lock, or gems.locked when only it exists, beside the gemspec when one is named",
            "gemspec": "Repository-relative .gemspec file, read when the lockfile isn't tracked; default the one .gemspec file beside the lockfile"
        }),
        template_inputs: None,
        template_execution: None,
        detects: &[
            "Gemfile.lock",
            "gems.locked",
            "**/Gemfile.lock",
            "**/gems.locked",
            "*.gemspec",
            "**/*.gemspec",
        ],
        ..Descriptor::default()
    }
}

pub fn runs_tools(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    // What it reads once tracked, beside what an input names: a named gemspec's lockfiles, a named lockfile's gemspecs.
    let mut hints = named(inputs, &["lockfile", "gemspec"]);
    for input in ["lockfile", "gemspec"] {
        if let Some(named) = path(inputs, input) {
            hints.extend(under(&parent(&named), &["Gemfile.lock", "gems.locked", "*.gemspec"]));
        }
    }
    if hints.is_empty() {
        return under(".", &["Gemfile.lock", "gems.locked", "*.gemspec"]);
    }
    hints.sort();
    hints.dedup();
    hints
}

/// The default pipeline of the `bundler` library's stages.
pub fn collect(cx: &Context) -> Result<Value> {
    extract(cx, defaults)
}

/// The module a Starlark script loads to compose the built-in (experimental).
pub use projections_extractor_bundler::script::SCRIPT_MODULE;

/// The pipeline `script` composes from the `bundler` library's stages, and its own (experimental).
pub fn collect_script(cx: &Context, script: &projections_extractor_bundler::script::Script) -> Result<Value> {
    projections_extractor_bundler::script::collect_script(cx, script)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_named_file_s_fallbacks_are_relevant_too() {
        let gemspec = relevance(&serde_json::json!({"gemspec": "examples/ext/ext.gemspec"}));
        assert!(
            gemspec.iter().any(|hint| hint.ends_with("examples/ext/Gemfile.lock")),
            "{gemspec:?}"
        );
        let lockfile = relevance(&serde_json::json!({"lockfile": "apps/web/Gemfile.lock"}));
        assert!(lockfile.iter().any(|hint| hint.ends_with("apps/web/*.gemspec")), "{lockfile:?}");
    }
}
