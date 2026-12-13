//! A package's plan re-read for the definition that adopts it, whose own inputs the extractor reads.

use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

use super::{Package, Plan, Program, module, need, planned, resolve};
use crate::explore::typescript::{
    choice, entries,
    tsconfig::{self, Tsconfig},
};

/// A package's plan re-read for the definition that adopts it (`inputs`, its own), which the extractor reads rather
/// than the proposal: its `inputs.tsconfig`, when it names another, is the program; and its `inputs.entrypoints`, when
/// it has them, are the entry points in place of the package's exports, so what the exports need goes, and each entry
/// point it names must instead be committed (a pattern must match a committed module), as must the tsconfig it names. The proposal's own `inputs`
/// stay, as explore proposes them.
pub(in crate::explore::typescript) fn adopted(
    project: &Path,
    files: &[String],
    listed: &BTreeSet<&str>,
    package: &Package,
    program: &Program,
    mut plan: Plan,
    inputs: &Value,
) -> Plan {
    let proposed = plan.inputs["tsconfig"].as_str().map(str::to_owned);
    let named = inputs["tsconfig"]
        .as_str()
        .map(|path| tsconfig::join("", path).unwrap_or_else(|| path.to_owned()));
    let own = named.as_deref().filter(|path| Some(*path) != proposed.as_deref());
    // A tsconfig it names that isn't committed, or can't be read, is one the extractor can't load either.
    let readable = |path: &str| program.listed.contains(path).then(|| Tsconfig::read(project, path)).flatten();
    if let Some(path) = own
        && readable(path).is_none()
    {
        plan.needs = vec![need(format!(
            "its definition's inputs.tsconfig {path} isn't a committed tsconfig that can be read: name the package's tsconfig"
        ))];
        plan.builds = Vec::new();
        plan.entries = Vec::new();
        return plan;
    }
    let mut plan = match own
        .and_then(readable)
        .and_then(|config| planned(project, files, listed, package, program, Some(config)))
    {
        Some(replanned) => Plan {
            inputs: plan.inputs,
            ..replanned
        },
        None => plan,
    };
    let Some(entrypoints) = inputs.get("entrypoints") else {
        return plan;
    };
    let Some(config) = own.or(proposed.as_deref()).and_then(|path| Tsconfig::read(project, path)) else {
        return plan;
    };
    let covered = config.covers(files);
    let mut needs = Vec::new();
    let mut sources = Vec::new();
    for path in entry_paths(entrypoints) {
        let path = tsconfig::join("", path).unwrap_or_else(|| path.to_owned());
        if path.contains('*') {
            // As the extractor expands it: only the modules it matches, a script's CommonJS too, never an ambient
            // declaration (`global.d.ts`), which exports nothing.
            let candidates = program.listed.iter().copied().filter(|file| script_or_source(file));
            let matched: Vec<String> = entries::pattern_matches(&path, candidates)
                .into_iter()
                .map(|(_, file)| file.to_owned())
                .filter(|file| module(project, file))
                .collect();
            if matched.is_empty() {
                needs.push(need(format!(
                    "its definition's inputs.entrypoints pattern {path} matches no committed module: name its source files"
                )));
            }
            sources.extend(matched);
        } else if program.listed.contains(path.as_str()) {
            // The extractor reads the file it names, which must be committed; its source stands in for its imports.
            let source = resolve(&config, &covered, program.listed, &path).map_or_else(|| path.clone(), |(file, _)| file);
            sources.push(source);
        } else {
            needs.push(need(format!(
                "its definition's inputs.entrypoints names {path}, which isn't committed: name a committed source file"
            )));
        }
    }
    let graph = crate::explore::typescript::imports::Graph::new(project, program.listed, package.directory);
    let imports = |file: &str| graph.imports(file);
    let checked = choice::program(&config, &imports, program.listed, &sources);
    plan.builds = (program.builds)(&config, &checked.bare);
    plan.needs = needs;
    plan.entries = sources;
    plan
}

/// Whether the extractor reads a file a pattern in `inputs.entrypoints` matches: a source or script outside installed
/// packages.
fn script_or_source(file: &str) -> bool {
    [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"]
        .iter()
        .any(|extension| file.ends_with(extension))
        && !file.split('/').any(|part| part == "node_modules")
}

/// The paths `inputs.entrypoints` names: a path, an array of paths and subpath-to-path objects, or one
/// subpath-to-path object.
fn entry_paths(entrypoints: &Value) -> Vec<&str> {
    fn mapped(value: &Value) -> Vec<&str> {
        value
            .as_object()
            .into_iter()
            .flat_map(|mapping| mapping.values())
            .filter_map(Value::as_str)
            .collect()
    }
    match entrypoints {
        Value::String(path) => vec![path.as_str()],
        Value::Array(items) => items
            .iter()
            .flat_map(|item| item.as_str().map_or_else(|| mapped(item), |path| vec![path]))
            .collect(),
        other => mapped(other),
    }
}
