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
    // Said here, where its process's stderr is only recorded, so its process needn't.
    if deprecation(id).is_some() {
        say_deprecated(id);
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

/// Where a command runs this executable's extractor entrypoint, and the built-in it names: its program is `projections`,
/// and `__extract` is its subcommand, after any of the CLI's global options; its ID may follow the entrypoint's options.
fn entrypoint<'a>(command: &[&'a str]) -> Option<(usize, &'a str)> {
    let (program, arguments) = command.split_first()?;
    let name = Path::new(program).file_name()?.to_str()?;
    if !(name == "projections" || name.eq_ignore_ascii_case("projections.exe")) {
        return None;
    }
    let mut at = None;
    let mut index = 0;
    while index < arguments.len() {
        let argument = arguments[index];
        if VALUED_OPTIONS.contains(&argument) {
            index += 2;
            continue;
        }
        index += 1;
        match at {
            None if argument == ENTRYPOINT => at = Some(index),
            None if argument.starts_with('-') => {}
            None => return None,
            Some(entry) if !argument.starts_with('-') => return Some((entry, argument)),
            Some(_) => {}
        }
    }
    None
}

/// The built-in a definition runs, by name or through this executable's entrypoint
/// (`{"command": ["projections", "__extract", "<id>"]}`).
fn built_in(definition: &Value) -> Option<&str> {
    if let Some(id) = definition["extractor"].as_str() {
        return Some(id);
    }
    let command: Vec<&str> = definition["extractor"]["command"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    entrypoint(&command).map(|(_, id)| id)
}

/// Tells a command that runs a deprecated built-in through this executable's entrypoint that the runner said it's
/// deprecated ([`warn_deprecated`]), so a failure that replays its stderr doesn't say it twice. Only when its program is
/// `this` executable, which knows the flag, and then the command runs it by its path: another `projections`, such as an
/// older release, is left as written.
pub fn mark_warned(argv: &mut Vec<String>, this: &Path) {
    let command: Vec<&str> = argv.iter().map(String::as_str).collect();
    if let Some((_, id)) = entrypoint(&command)
        && deprecation(id).is_some()
        && !command.contains(&WARNED)
        && is_this(command[0], this)
    {
        // Last, as [`command`] adds it, so what reports a run reads the ID where the command wrote it; but before a `--`,
        // after which it would be an argument.
        let at = argv.iter().position(|argument| argument == "--").unwrap_or(argv.len());
        argv.insert(at, WARNED.into());
        // And run this executable by its path, as found: the process may start elsewhere, where a `PATH` entry
        // relative to its directory finds another `projections`.
        argv[0] = this.to_string_lossy().into_owned();
    }
}

/// Whether `program`, a path or a name found on `PATH` (with Windows' executable extensions), is the executable at
/// `this`.
fn is_this(program: &str, this: &Path) -> bool {
    let path = Path::new(program);
    let found = if path.components().count() > 1 {
        Some(path.to_path_buf())
    } else {
        crate::runtime::which(program)
    };
    let canonical = |path: &Path| path.canonicalize().ok();
    found.is_some_and(|found| canonical(&found).is_some_and(|found| canonical(this) == Some(found)))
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
            json!([
                "/usr/local/bin/projections",
                "__extract",
                "--cache-dir",
                "/tmp/cache",
                "efcore-schema"
            ]),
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
                "projections.exe",
                "-C",
                "app",
                "--offline",
                "__extract",
                "--directory",
                "app",
                "efcore-schema"
            ]),
        ] {
            assert_eq!(
                built_in(&json!({"extractor": {"command": command}})),
                Some("efcore-schema"),
                "{command}"
            );
        }
        for command in [
            json!(["node", "extract.mjs"]),
            json!(["custom-tool", "__extract", "efcore-schema"]),
            json!(["/opt/projections.old", "__extract", "efcore-schema"]),
            json!(["projections.wrapper", "__extract", "efcore-schema"]),
            json!(["projections", "show", "__extract", "efcore-schema"]),
            json!(["projections", "__extract", "--cache-dir", "x"]),
        ] {
            assert_eq!(built_in(&json!({"extractor": {"command": command}})), None, "{command}");
        }
    }

    #[test]
    fn the_runner_marks_an_entrypoint_command_for_a_deprecated_name_once_and_only_its_own() {
        let this = std::env::current_exe().unwrap();
        let program = this.to_string_lossy().into_owned();
        let marked = |command: &[&str], this: &std::path::Path| {
            let mut argv: Vec<String> = command.iter().map(|argument| (*argument).to_owned()).collect();
            super::mark_warned(&mut argv, this);
            argv
        };
        // Its program must be named `projections` to be the entrypoint at all; a test binary isn't, so one is made.
        let directory = tempfile::tempdir().unwrap();
        let projections = directory.path().join(if cfg!(windows) { "projections.exe" } else { "projections" });
        std::fs::copy(&this, &projections).unwrap();
        let own = projections.to_string_lossy().into_owned();
        // Any built-in the ledger lists; none while it lists none.
        if let Some(id) = super::IDS.iter().find(|id| super::deprecation(id).is_some()) {
            assert_eq!(
                marked(&[&own, "-C", "app", "__extract", id], &projections),
                [own.as_str(), "-C", "app", "__extract", id, "--warned"]
            );
            assert_eq!(
                marked(&[&own, "__extract", "--warned", id], &projections),
                [own.as_str(), "__extract", "--warned", id]
            );
            assert_eq!(
                marked(&[&own, "__extract", "--", id], &projections),
                [own.as_str(), "__extract", "--warned", "--", id]
            );
            // Another `projections`, such as an older release, may not know the flag.
            assert_eq!(marked(&[&own, "__extract", id], &this), [own.as_str(), "__extract", id]);
        }
        assert_eq!(
            marked(&[&program, "__extract", "workspace-dependencies"], &this),
            [program.as_str(), "__extract", "workspace-dependencies"]
        );
    }
}
