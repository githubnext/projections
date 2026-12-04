//! What a package's `typescript-public-api` proposal reads: of its tsconfig files, the one whose `include` covers its
//! entry points, and, when the extractor wouldn't find an entry point in that tsconfig's program by itself, the
//! source each subpath comes from, named in `inputs.entrypoints` for the person adopting it to check.

use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::Path;

use super::entries::{self, Export};
use super::tsconfig::{self, Tsconfig};
use super::versions;

/// What a package's proposal reads (`inputs`), what it still needs, and how many sources its tsconfig includes.
pub(super) struct Plan {
    pub inputs: Value,
    pub needs: Vec<Value>,
    pub sources: usize,
}

/// The package a plan is for.
pub(super) struct Package<'a> {
    pub directory: &'a str,
    pub manifest: &'a Value,
    pub exports: &'a [Export],
    /// Its `typesVersions` tables in order, and the compiler version their ranges are read against.
    pub tables: versions::Tables,
    pub version: [u32; 3],
}

/// Where an export's source was found.
struct Sources {
    files: Vec<String>,
    /// Whether the extractor finds them in the tsconfig's program by itself: committed files it includes.
    found: bool,
}

/// The tsconfig files a package in `directory` may be read with: those beside its manifest, and those they reference
/// within the package.
fn tsconfigs(project: &Path, files: &[String], directory: &str) -> Vec<Tsconfig> {
    let beside: Vec<Tsconfig> = files
        .iter()
        .filter(|file| tsconfig::parent(file) == directory)
        .filter(|file| {
            let name = file.rsplit('/').next().unwrap_or(file);
            name.starts_with("tsconfig") && name.ends_with(".json")
        })
        .filter_map(|file| Tsconfig::read(project, file))
        .collect();
    let within = |path: &String| directory.is_empty() || path.starts_with(&format!("{directory}/"));
    let referenced: BTreeSet<&String> = beside
        .iter()
        .flat_map(|config| &config.references)
        .filter(|path| within(path) && !beside.iter().any(|config| &config.path == *path))
        .collect();
    let referenced: Vec<Tsconfig> = referenced.into_iter().filter_map(|path| Tsconfig::read(project, path)).collect();
    beside.into_iter().chain(referenced).collect()
}

/// Whether a file is a test, which a tsconfig for the package's API needn't include.
fn test(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.contains(".test.") || name.contains(".spec.")
}

/// A target's source: a committed file the tsconfig includes, one it builds the target from, any committed file the
/// target names, or the same path under `src/`; with whether the extractor finds it by itself.
fn resolve(config: &Tsconfig, covered: &[&String], listed: &BTreeSet<&str>, directory: &str, target: &str) -> Option<(String, bool)> {
    let committed = entries::committed(listed, target);
    if let Some(file) = committed.iter().find(|file| covered.contains(file)) {
        return Some((file.clone(), true));
    }
    config
        .sources_of(target, covered)
        .into_iter()
        .find(|source| listed.contains(source.as_str()))
        .or_else(|| committed.into_iter().next())
        .or_else(|| entries::conventional(listed, directory, target))
        .map(|file| (file, false))
}

/// An export's sources, through its targets or, when none has one, what `typesVersions` maps its subpath to.
fn sources(config: &Tsconfig, covered: &[&String], listed: &BTreeSet<&str>, package: &Package, export: &Export) -> Sources {
    let mut found = export
        .targets
        .iter()
        .map(|target| resolve(config, covered, listed, package.directory, target))
        .collect::<Vec<_>>();
    if found.iter().all(Option::is_none) {
        found = versions::targets(package.manifest, &package.tables, &export.subpath, package.version)
            .iter()
            .filter_map(|target| tsconfig::join(package.directory, target))
            .map(|target| resolve(config, covered, listed, package.directory, &target).map(|(file, _)| (file, false)))
            .collect();
    }
    let mut files = Vec::new();
    for (file, _) in found.iter().flatten() {
        if !files.contains(file) {
            files.push(file.clone());
        }
    }
    let alone = !found.is_empty() && found.iter().all(|item| item.as_ref().is_some_and(|(_, alone)| *alone));
    Sources { files, found: alone }
}

/// A configuration need, in words.
fn need(message: String) -> Value {
    json!({"kind": "configuration", "message": message})
}

/// The tsconfig a package's proposal reads (the one covering the most entry points, then including the fewest
/// tests, then `tsconfig.json`), and its entry points when the extractor wouldn't find them in its program by itself.
pub(super) fn plan(project: &Path, files: &[String], listed: &BTreeSet<&str>, package: &Package) -> Option<Plan> {
    let (fixed, wildcards): (Vec<&Export>, Vec<&Export>) = package.exports.iter().partition(|export| !export.wildcard());
    let (_, config, found, covered) = tsconfigs(project, files, package.directory)
        .into_iter()
        .filter(|config| !config.solution())
        .map(|config| {
            let covered = config.covers(files);
            let found: Vec<Sources> = fixed
                .iter()
                .map(|export| sources(&config, &covered, listed, package, export))
                .collect();
            let reached = found
                .iter()
                .filter(|sources| sources.files.iter().any(|file| covered.contains(&file)))
                .count();
            let tests = covered.iter().filter(|file| test(file)).count();
            let named = config.path.rsplit('/').next() == Some("tsconfig.json");
            ((reached, std::cmp::Reverse(tests), named), config, found, covered)
        })
        .max_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.path.cmp(&a.1.path)))?;
    let mut inputs = json!({"tsconfig": config.path});
    let mut needs = Vec::new();
    let explicit = found.iter().any(|sources| !sources.found);
    let fix = "set inputs.entrypoints to its source files";
    for (export, sources) in fixed.iter().zip(&found) {
        if sources.files.is_empty() {
            let target = export.targets.first().map_or("", String::as_str);
            needs.push(need(format!(
                "its entry point {target} isn't committed, and {} doesn't build it from a source file it includes: {fix}",
                config.path
            )));
        } else if explicit && sources.files.len() > 1 {
            needs.push(need(format!(
                "its export {} has several sources ({}), which one entry point can't name: {fix}",
                export.subpath,
                sources.files.join(", ")
            )));
        }
    }
    for export in &wildcards {
        let built: Vec<String> = export
            .targets
            .iter()
            .flat_map(|target| config.sources_of(target, &covered))
            .collect();
        if !export
            .targets
            .iter()
            .any(|target| entries::wildcard_matches(listed, target, &built))
        {
            needs.push(need(format!(
                "its pattern export {} matches no committed source: {fix}",
                export.subpath
            )));
        } else if explicit {
            needs.push(need(format!(
                "its other entry points need inputs.entrypoints, which can't name its pattern export {}: {fix}",
                export.subpath
            )));
        }
    }
    if explicit && needs.is_empty() {
        let entrypoints: Map<String, Value> = fixed
            .iter()
            .zip(&found)
            .map(|(export, sources)| (export.subpath.clone(), json!(sources.files[0])))
            .collect();
        inputs["entrypoints"] = Value::Object(entrypoints);
    }
    Some(Plan {
        inputs,
        needs,
        sources: covered.len(),
    })
}

/// The time a proposal gets: two minutes, for a cold module cache, and a tenth of a second more for each source its
/// tsconfig includes, in whole seconds up to the most a definition may set.
pub(super) fn timeout(sources: usize) -> u64 {
    let milliseconds = 120_000 + 100 * u64::try_from(sources).unwrap_or(u64::MAX / 200);
    milliseconds.div_ceil(1000).saturating_mul(1000).min(300_000)
}
