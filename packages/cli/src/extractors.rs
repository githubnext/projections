//! Built-in extractors. Each runs as its own process, `projections __extract
//! <id>`, through the same path as a custom extractor's command.

use crate::runtime::Runner;
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::path::Path;

pub use projections_extractor_catalog::{
    Ecosystem, IDS, Packages, Program, catalog, configuration, default_definitions, default_timeout_ms, deprecation, determinism,
    field_phrases, network, noun, packages, per_file_input, programs, reads_files_only, reads_node_packages, relevance, requires_trust,
    scope, unsupported_lockfile,
};

/// When the built-in extractor a catalog entry describes needs `--trust`, in the reference docs' words
/// (`trustText` in tools/scripts/reference-docs/shared.mjs). `when-executing-tools` is conditional: whether
/// a definition runs tools depends on its inputs, so it never reads as always.
pub fn trust_requirement(descriptor: &Value) -> &'static str {
    if descriptor["trust"] == "none" {
        "no"
    } else {
        "when it runs ecosystem tools or repository code"
    }
}

/// Whether a catalog entry's definition template runs tools or repository code, and so needs `--trust`,
/// as `explore` and a sweep decide it: `does` or `doesn't` for a conditional extractor, nothing for one
/// that never needs trust.
pub fn template_trust(descriptor: &Value) -> Option<&'static str> {
    if descriptor["trust"] == "none" {
        None
    } else if requires_trust(&descriptor["template"]) {
        Some("does")
    } else {
        Some("doesn't")
    }
}

/// The hidden subcommand that runs one built-in extractor.
pub const ENTRYPOINT: &str = "__extract";

/// The argv that runs the built-in extractor `id`: this executable's extractor
/// entrypoint, given this executable's own helper configuration.
pub fn command(runner: &Runner, id: &str) -> Result<Vec<String>> {
    ensure!(
        projections_extractor_catalog::exists(id),
        "No built-in extractor is registered for {id}"
    );
    let mut argv = vec![runner.executable()?.to_string_lossy().into_owned(), ENTRYPOINT.into(), id.into()];
    // The runner said it already ([`warn_deprecated`]); the process's stderr is only recorded.
    if deprecation(id).is_some() {
        argv.push(WARNED.into());
    }
    // The extractor process receives only the declared environment, so this
    // executable tells its own entrypoint where its helpers are.
    if let Some(directory) = crate::assets::collector_override()? {
        argv.extend(["--helpers".into(), directory.to_string_lossy().into_owned()]);
    } else if crate::assets::embedded_helpers()
        && let Ok(cache) = crate::cache::base()
    {
        argv.extend(["--cache-dir".into(), cache.to_string_lossy().into_owned()]);
    }
    Ok(argv)
}

/// The flag the runner passes a deprecated built-in's process, having said it is deprecated itself.
pub const WARNED: &str = "--warned";

/// The options of the extractor entrypoint, its own and the CLI's global ones, that take the next argument as their value.
const VALUED_OPTIONS: &[&str] = &["--helpers", "--cache-dir", "--root", "--directory", "-C"];

/// The built-in a definition runs, by name or through this executable's entrypoint
/// (`{"command": ["projections", "__extract", "<id>"]}`).
fn built_in(definition: &Value) -> Option<&str> {
    if let Some(id) = definition["extractor"].as_str() {
        return Some(id);
    }
    let command = definition["extractor"]["command"].as_array()?;
    let at = command.iter().position(|argument| argument == ENTRYPOINT)?;
    let mut arguments = command[at + 1..].iter().filter_map(Value::as_str);
    // Options may come before its ID: the entrypoint's, and the CLI's global ones.
    while let Some(argument) = arguments.next() {
        if VALUED_OPTIONS.contains(&argument) {
            arguments.next();
        } else if !argument.starts_with('-') {
            return Some(argument);
        }
    }
    None
}

/// Says once per process, when `definition` runs a built-in whose extractor moved to its ecosystem's registry, that
/// its name is deprecated, in the ledger's words: the package and how to reference it ([`deprecation`]). The runner
/// says it before reusing CI's or the cache's extraction too, since either stands for a run of the name.
pub fn warn_deprecated(definition: &Value) {
    if let Some(id) = built_in(definition) {
        say_deprecated(id);
    }
}

/// [`warn_deprecated`] for the built-in `id`.
pub fn say_deprecated(id: &str) {
    static SAID: std::sync::Mutex<std::collections::BTreeSet<String>> = std::sync::Mutex::new(std::collections::BTreeSet::new());
    if let Some(warning) = deprecation(id)
        && SAID.lock().is_ok_and(|mut said| said.insert(id.to_owned()))
    {
        eprintln!("projections: warning: {warning}");
    }
}

/// Runs a built-in extractor on `root` and returns its normalized extraction.
pub fn collect(root: &Path, definition: &Value, runner: &Runner) -> Result<Value> {
    let id = definition["extractor"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("extractor must name a built-in extractor"))?;
    let argv = command(runner, id)?;
    let extraction = runner.run_extractor(definition, &argv, root, root)?;
    crate::engine("normalize", json!({"extraction":extraction}))
}

#[cfg(test)]
mod tests {
    use super::built_in;
    use serde_json::json;

    #[test]
    fn a_definition_runs_a_built_in_by_name_or_through_the_entrypoint_whatever_its_options() {
        assert_eq!(built_in(&json!({"extractor": "efcore-schema"})), Some("efcore-schema"));
        for command in [
            json!(["projections", "__extract", "efcore-schema"]),
            json!(["projections", "__extract", "--cache-dir", "/tmp/cache", "efcore-schema"]),
            json!([
                "projections",
                "__extract",
                "--helpers",
                "/opt/helpers",
                "--warned",
                "efcore-schema",
                "--cache-dir",
                "x"
            ]),
            json!(["projections", "__extract", "--cache-dir=/tmp/cache", "efcore-schema"]),
            json!(["projections", "__extract", "--root", ".", "efcore-schema"]),
            json!([
                "projections",
                "__extract",
                "-C",
                "app",
                "--directory",
                "app",
                "--offline",
                "efcore-schema"
            ]),
            json!(["projections", "-C", "app", "__extract", "-Capp", "efcore-schema"]),
        ] {
            assert_eq!(
                built_in(&json!({"extractor": {"command": command}})),
                Some("efcore-schema"),
                "{command}"
            );
        }
        assert_eq!(built_in(&json!({"extractor": {"command": ["node", "extract.mjs"]}})), None);
        assert_eq!(
            built_in(&json!({"extractor": {"command": ["projections", "__extract", "--cache-dir", "x"]}})),
            None
        );
    }
}
