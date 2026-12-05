//! What a package's `typescript-public-api` proposal reads: of its tsconfig files, the one whose `include` covers its
//! entry points, and, when the extractor wouldn't find an entry point in that tsconfig's program by itself, the
//! source each subpath comes from, named in `inputs.entrypoints` for the person adopting it to check.

use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::Path;

use super::entries::{self, Export};
use super::tsconfig::{self, Tsconfig};
use super::versions;

/// What a package's proposal reads (`inputs`), what it still needs, how many sources its tsconfig includes, its entry
/// points' sources, and, when it needs nothing, each subpath's sources (`subpaths`), which name it among several
/// packages' entry points.
pub(super) struct Plan {
    pub inputs: Value,
    pub needs: Vec<Value>,
    pub sources: usize,
    /// The source files its entry points come from.
    pub entries: Vec<String>,
    /// Each subpath and its source, when it needs nothing.
    pub subpaths: Vec<(String, String)>,
}

/// The package a plan is for.
pub(super) struct Package<'a> {
    pub directory: &'a str,
    pub manifest: &'a Value,
    pub exports: &'a [Export],
    /// Whether it exports data or styles (`./package.json`), which the extractor would read by itself.
    pub skipped: bool,
    /// Its `typesVersions` tables in order, and the compiler version their ranges are read against.
    pub tables: versions::Tables,
    pub version: [u32; 3],
}

/// Where an export's source was found.
struct Sources {
    files: Vec<String>,
    /// Whether the extractor finds them in the tsconfig's program by itself, from the targets alone.
    alone: bool,
    /// A target of several (an `import` and a `require` condition) that has no source.
    missing: Option<String>,
}

/// A pattern export's subpaths: those the extractor finds by itself, from the pattern alone in the tsconfig's program,
/// or else those its sources' patterns match, which `inputs.entrypoints` must name.
struct Expansion {
    subpaths: Vec<(String, String)>,
    alone: bool,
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

/// A target's source, with whether the extractor finds it by itself: a committed file the tsconfig includes that the
/// extractor tries for the target, else a committed source it includes, one it builds the target from, or any
/// committed file the target names.
fn resolve(config: &Tsconfig, covered: &[&String], listed: &BTreeSet<&str>, target: &str) -> Option<(String, bool)> {
    if let Some(file) = entries::discoverable(target).into_iter().find(|file| covered.contains(&file)) {
        return Some((file, true));
    }
    let committed = entries::committed(listed, target);
    committed
        .iter()
        .find(|file| covered.contains(file))
        .cloned()
        .or_else(|| {
            config
                .sources_of(target, covered)
                .into_iter()
                .find(|source| listed.contains(source.as_str()))
        })
        .or_else(|| committed.into_iter().next())
        .map(|file| (file, false))
}

/// An export's sources: its targets', else the first `typesVersions` maps its subpath to, else the same path under `src/`.
fn sources(config: &Tsconfig, covered: &[&String], listed: &BTreeSet<&str>, package: &Package, export: &Export) -> Sources {
    let found: Vec<Option<(String, bool)>> = export
        .targets
        .iter()
        .map(|target| resolve(config, covered, listed, target))
        .collect();
    if found.iter().any(Option::is_some) {
        let mut files = Vec::new();
        for (file, _) in found.iter().flatten() {
            if !files.contains(file) {
                files.push(file.clone());
            }
        }
        return Sources {
            files,
            alone: found.iter().all(|item| item.as_ref().is_some_and(|(_, alone)| *alone)),
            missing: export
                .targets
                .iter()
                .zip(&found)
                .find(|(_, item)| item.is_none())
                .map(|(target, _)| target.clone()),
        };
    }
    if let Some(file) = versions::targets(package.manifest, &package.tables, &export.subpath, package.version)
        .iter()
        .filter_map(|target| tsconfig::join(package.directory, target))
        .find_map(|target| resolve(config, covered, listed, &target).map(|(file, _)| file))
    {
        return Sources {
            files: vec![file],
            alone: false,
            missing: None,
        };
    }
    // Each condition's own source where convention puts it, so none is dropped.
    let conventional: Vec<Option<String>> = export
        .targets
        .iter()
        .map(|target| entries::conventional(listed, package.directory, target))
        .collect();
    let mut files: Vec<String> = Vec::new();
    for file in conventional.iter().flatten() {
        if !files.contains(file) {
            files.push(file.clone());
        }
    }
    Sources {
        missing: (!files.is_empty())
            .then(|| {
                export
                    .targets
                    .iter()
                    .zip(&conventional)
                    .find(|(_, file)| file.is_none())
                    .map(|(target, _)| target.clone())
            })
            .flatten(),
        files,
        alone: false,
    }
}

/// A pattern export's subpaths in the tsconfig's program, through the pattern itself, else through its same-stem source
/// patterns or those the tsconfig builds it from, among committed files.
fn expansion(project: &Path, config: &Tsconfig, covered: &[&String], listed: &BTreeSet<&str>, export: &Export) -> Expansion {
    let mut found = expanded(config, covered, listed, export);
    // A file that isn't a module (an ambient `global.d.ts`) exports nothing, so it is no subpath.
    found.subpaths.retain(|(_, file)| module(project, file));
    found
}

/// A line that imports or exports something.
static MODULE_SYNTAX: std::sync::LazyLock<Option<regex::Regex>> =
    std::sync::LazyLock::new(|| regex::Regex::new(r"(?m)^\s*(?:import|export)\b").ok());

/// Whether a source is a module: it imports or exports something.
fn module(project: &Path, file: &str) -> bool {
    std::fs::read_to_string(project.join(file)).map_or(true, |text| MODULE_SYNTAX.as_ref().is_none_or(|pattern| pattern.is_match(&text)))
}

fn expanded(config: &Tsconfig, covered: &[&String], listed: &BTreeSet<&str>, export: &Export) -> Expansion {
    for target in &export.targets {
        let subpaths = entries::expand(&export.subpath, target, covered.iter().map(|file| file.as_str()));
        if !subpaths.is_empty() {
            return Expansion { subpaths, alone: true };
        }
    }
    let subpaths = export
        .targets
        .iter()
        .flat_map(|target| {
            tsconfig::with_source_extensions(target)
                .into_iter()
                .chain(config.sources_of(target, covered))
        })
        .map(|pattern| entries::expand(&export.subpath, &pattern, listed.iter().copied()))
        .find(|subpaths| !subpaths.is_empty())
        .unwrap_or_default();
    Expansion { subpaths, alone: false }
}

/// Directories of tests and tooling, which the files explore lists leave out.
const TOOLING: [&str; 11] = [
    "test",
    "tests",
    "__tests__",
    "spec",
    "specs",
    "e2e",
    "scripts",
    "script",
    "examples",
    "fixtures",
    "bench",
];

/// Whether a tsconfig's program holds more than its entry points need: tests, a tooling directory, or sources outside
/// the directory the entry points share.
fn broader(config: &Tsconfig, covered: &[&String], found: &[Sources], expanded: &[Expansion]) -> bool {
    let sources: Vec<&String> = found
        .iter()
        .flat_map(|sources| &sources.files)
        .chain(
            expanded
                .iter()
                .flat_map(|expansion| expansion.subpaths.iter().map(|(_, file)| file)),
        )
        .collect();
    if sources.is_empty() {
        return false;
    }
    let shared = tsconfig::common_directory(&sources);
    let within = |file: &str| shared.is_empty() || file.starts_with(&format!("{shared}/"));
    covered.iter().any(|file| test(file) || !within(file)) || config.includes_directory(&TOOLING)
}

/// A configuration need, in words.
fn need(message: String) -> Value {
    json!({"kind": "configuration", "message": message})
}

/// The tsconfig a package's proposal reads (the one covering the most entry points, then including the fewest
/// tests, then `tsconfig.json`), and its entry points when the extractor wouldn't find them in its program by itself.
pub(super) fn plan(project: &Path, files: &[String], listed: &BTreeSet<&str>, package: &Package) -> Option<Plan> {
    let (fixed, patterns): (Vec<&Export>, Vec<&Export>) = package.exports.iter().partition(|export| !export.wildcard());
    let (_, config, found, expanded, covered) = tsconfigs(project, files, package.directory)
        .into_iter()
        .filter(|config| !config.solution())
        .map(|config| {
            let covered = config.covers(files);
            let found: Vec<Sources> = fixed
                .iter()
                .map(|export| sources(&config, &covered, listed, package, export))
                .collect();
            let expanded: Vec<Expansion> = patterns
                .iter()
                .map(|export| expansion(project, &config, &covered, listed, export))
                .collect();
            let reached = found
                .iter()
                .filter(|sources| sources.files.iter().any(|file| covered.contains(&file)))
                .count()
                + expanded
                    .iter()
                    .filter(|expansion| expansion.subpaths.iter().any(|(_, file)| covered.contains(&file)))
                    .count();
            let tests = covered.iter().filter(|file| test(file)).count();
            let named = config.path.rsplit('/').next() == Some("tsconfig.json");
            ((reached, std::cmp::Reverse(tests), named), config, found, expanded, covered)
        })
        .max_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.path.cmp(&a.1.path)))?;
    let mut inputs = json!({"tsconfig": config.path});
    let mut needs = Vec::new();
    // A skipped data export (`./package.json`) is one more the extractor would try to read by itself, and a tsconfig
    // broader than the entry points would check its tests and scripts too, which may not compile on their own.
    let explicit = package.skipped
        || found.iter().any(|sources| !sources.alone)
        || expanded.iter().any(|expansion| !expansion.alone)
        || broader(&config, &covered, &found, &expanded);
    let fix = "set inputs.entrypoints to its source files";
    for (export, sources) in fixed.iter().zip(&found) {
        if sources.files.is_empty() {
            let target = export.targets.first().map_or("", String::as_str);
            needs.push(need(format!(
                "its entry point {target} isn't committed, and {} doesn't build it from a source file it includes: {fix}",
                config.path
            )));
        } else if let Some(target) = &sources.missing {
            needs.push(need(format!(
                "its export {} names {target}, which has no source: {fix}",
                export.label()
            )));
        } else if explicit && sources.files.len() > 1 {
            needs.push(need(format!(
                "its export {} has several sources ({}), which one entry point can't name: {fix}",
                export.label(),
                sources.files.join(", ")
            )));
        }
    }
    for (export, expansion) in patterns.iter().zip(&expanded) {
        if expansion.subpaths.is_empty() {
            needs.push(need(format!(
                "its pattern export {} matches no committed source: {fix}",
                export.label()
            )));
        }
    }
    let mut subpaths = Vec::new();
    if needs.is_empty() {
        for (export, sources) in fixed.iter().zip(&found) {
            subpaths.extend(sources.files.iter().map(|file| (export.subpath.clone(), file.clone())));
        }
        subpaths.extend(expanded.iter().flat_map(|expansion| expansion.subpaths.iter().cloned()));
    }
    if explicit && needs.is_empty() {
        let mut entrypoints = Map::new();
        // Each subpath's condition branches, of which those reaching their own sources are entries.
        let fixed: Vec<(&str, &[String], Vec<&str>)> = fixed
            .iter()
            .zip(&found)
            .map(|(export, sources)| {
                let files = sources.files.iter().map(String::as_str).collect();
                (export.subpath.as_str(), export.conditions.as_slice(), files)
            })
            .collect();
        let patterns: Vec<(&str, &[String], Vec<&str>)> = patterns
            .iter()
            .zip(&expanded)
            .flat_map(|(export, expansion)| {
                expansion
                    .subpaths
                    .iter()
                    .map(|(subpath, file)| (subpath.as_str(), export.conditions.as_slice(), vec![file.as_str()]))
            })
            .collect();
        for branches in [fixed, patterns] {
            let mut subpaths: Vec<&str> = Vec::new();
            for (subpath, _, _) in &branches {
                if !subpaths.contains(subpath) {
                    subpaths.push(subpath);
                }
            }
            for subpath in subpaths {
                let reached: Vec<&(&str, &[String], Vec<&str>)> = branches.iter().filter(|branch| branch.0 == subpath).collect();
                let sources: Vec<(&[String], BTreeSet<&str>)> = reached
                    .iter()
                    .map(|(_, conditions, files)| (*conditions, files.iter().copied().collect()))
                    .collect();
                for (label, (_, _, files)) in entries::labels(subpath, &sources).into_iter().zip(reached) {
                    if let Some(label) = label {
                        entrypoints.entry(label).or_insert_with(|| json!(files[0]));
                    }
                }
            }
        }
        inputs["entrypoints"] = Value::Object(entrypoints);
    }
    let entries = found
        .iter()
        .flat_map(|sources| sources.files.iter().cloned())
        .chain(
            expanded
                .iter()
                .flat_map(|expansion| expansion.subpaths.iter().map(|(_, file)| file.clone())),
        )
        .collect();
    Some(Plan {
        inputs,
        needs,
        sources: covered.len(),
        entries,
        subpaths,
    })
}

/// The time a proposal gets: two minutes, for a cold module cache, and a tenth of a second more for each source its
/// tsconfig includes, in whole seconds up to the most a definition may set.
pub(super) fn timeout(sources: usize) -> u64 {
    let milliseconds = 120_000 + 100 * u64::try_from(sources).unwrap_or(u64::MAX / 200);
    milliseconds.div_ceil(1000).saturating_mul(1000).min(300_000)
}
