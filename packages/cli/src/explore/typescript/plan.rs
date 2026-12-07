//! What a package's `typescript-public-api` proposal reads: of its tsconfig files, the one whose `include` covers its
//! entry points, and, when the extractor wouldn't find an entry point in that tsconfig's program by itself, the
//! source each subpath comes from, named in `inputs.entrypoints` for the person adopting it to check.

use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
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
/// or else those its sources' patterns match, which `inputs.entrypoints` must name; and the pattern that matched them.
struct Expansion {
    subpaths: Vec<(String, String)>,
    alone: bool,
    pattern: String,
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

/// A `declare module "name"` block's name.
static DECLARED_MODULE: std::sync::LazyLock<Option<regex::Regex>> =
    std::sync::LazyLock::new(|| regex::Regex::new(r#"(?m)^\s*declare\s+module\s+['"]([^'"]+)['"]"#).ok());

/// The text outside a declaration file's `declare module` blocks: what it declares at its top level.
fn outside_module_blocks(text: &str, pattern: &regex::Regex) -> String {
    let mut outside = String::new();
    let mut rest = text;
    while let Some(found) = pattern.find(rest) {
        outside.push_str(&rest[..found.start()]);
        // A shorthand declaration (`declare module "x";`) has no block: scanning goes on after it.
        let Some(open) = rest[found.end()..].find(['{', ';']).map(|offset| found.end() + offset) else {
            outside.push_str(&rest[found.start()..]);
            return outside;
        };
        if rest[open..].starts_with(';') {
            rest = &rest[open + 1..];
            continue;
        }
        let mut depth = 0usize;
        let mut end = rest.len();
        for (index, character) in rest[open..].char_indices() {
            match character {
                '{' => depth += 1,
                '}' => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        end = open + index + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        rest = &rest[end..];
    }
    outside.push_str(rest);
    outside
}

/// Whether a subpath's types are a bundle of its package's ambient module declarations (`declare module "pkg/sub"`,
/// as dts-buddy writes) that declares no module for the subpath: the extractor finds no API for it there, so the
/// proposal leaves it out. A types-only subpath the bundle doesn't declare is one the package's types don't describe.
/// A declaration file that is a module (it imports or exports at its top level) exports its own API, whatever modules
/// it augments, so it is no bundle.
fn undeclared(project: &Path, name: &str, export: &Export) -> bool {
    let (Some(pattern), Some(module)) = (DECLARED_MODULE.as_ref(), MODULE_SYNTAX.as_ref()) else {
        return false;
    };
    let own = |module: &str| module == name || module.strip_prefix(name).is_some_and(|rest| rest.starts_with('/'));
    let specifier = format!("{name}{}", export.subpath.strip_prefix('.').unwrap_or(&export.subpath));
    !name.is_empty()
        && export.targets.iter().all(|target| {
            let Ok(text) = std::fs::read_to_string(project.join(target)) else {
                return false;
            };
            if module.is_match(&outside_module_blocks(&text, pattern)) {
                return false;
            }
            let declared: Vec<&str> = pattern
                .captures_iter(&text)
                .filter_map(|found| found.get(1))
                .map(|found| found.as_str())
                .collect();
            declared.iter().any(|module| own(module)) && !declared.contains(&specifier.as_str())
        })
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
            return Expansion {
                subpaths,
                alone: true,
                pattern: target.clone(),
            };
        }
    }
    export
        .targets
        .iter()
        .flat_map(|target| {
            tsconfig::with_source_extensions(target)
                .into_iter()
                .chain(config.sources_of(target, covered))
        })
        .map(|pattern| (entries::expand(&export.subpath, &pattern, listed.iter().copied()), pattern))
        .find(|(subpaths, _)| !subpaths.is_empty())
        .map_or_else(
            || Expansion {
                subpaths: Vec::new(),
                alone: false,
                pattern: String::new(),
            },
            |(subpaths, pattern)| Expansion {
                subpaths,
                alone: false,
                pattern,
            },
        )
}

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
    covered.iter().any(|file| test(file) || !within(file)) || config.includes_directory(&entries::TOOLING)
}

/// A configuration need, in words.
fn need(message: String) -> Value {
    json!({"kind": "configuration", "message": message})
}

/// The tsconfig a package's proposal reads (the one covering the most entry points, then including the fewest
/// tests, then `tsconfig.json`), and its entry points when the extractor wouldn't find them in its program by itself.
pub(super) fn plan(project: &Path, files: &[String], listed: &BTreeSet<&str>, package: &Package) -> Option<Plan> {
    let name = package.manifest["name"].as_str().unwrap_or_default();
    let (fixed, patterns): (Vec<&Export>, Vec<&Export>) = package
        .exports
        .iter()
        .filter(|export| export.wildcard() || !undeclared(project, name, export))
        .partition(|export| !export.wildcard());
    let (_, config, found, mut expanded, covered) = tsconfigs(project, files, package.directory)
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
    // A subpath left out (`undeclared`) is one the extractor would otherwise read from the manifest by itself.
    let explicit = package.skipped
        || fixed.len() + patterns.len() != package.exports.len()
        || found.iter().any(|sources| !sources.alone)
        || expanded.iter().any(|expansion| !expansion.alone)
        || broader(&config, &covered, &found, &expanded);
    let fix = "set inputs.entrypoints to its source files";
    let mut unmatched = Vec::new();
    for (export, expansion) in patterns.iter().zip(&expanded) {
        if expansion.subpaths.is_empty() {
            unmatched.push(need(format!(
                "its pattern export {} matches no committed source: {fix}",
                export.label()
            )));
        }
    }
    // A pattern's match that is a fixed export's own source (`./index` beside `.`) is that export, spelled again.
    let fixed_files: BTreeSet<String> = found.iter().flat_map(|sources| sources.files.iter().cloned()).collect();
    for expansion in &mut expanded {
        expansion.subpaths.retain(|(_, file)| !fixed_files.contains(file));
    }
    // A pattern that reaches most of the package's modules (`./*`) makes each of them an entry point, internal ones
    // too, in a program few machines hold: its matches are left out, under every condition it is reached through, and
    // the proposal names its other exports, so the extractor doesn't expand the pattern by itself. The person adopting
    // it names the modules that are the API.
    let mut reach: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for (export, expansion) in patterns.iter().zip(&expanded) {
        let modules = reach.entry(export.subpath.as_str()).or_default();
        modules.extend(expansion.subpaths.iter().map(|(_, file)| file.clone()));
    }
    reach.retain(|_, modules| modules.len() > MOST_PATTERN_ENTRIES);
    for (export, expansion) in patterns.iter().zip(expanded.iter_mut()) {
        if reach.contains_key(export.subpath.as_str()) {
            expansion.subpaths.clear();
        }
    }
    let capped: Vec<Value> = reach
        .iter()
        .map(|(subpath, modules)| {
            let modules = modules.len();
            need(format!(
                "its pattern export {subpath} reaches {modules} modules, more than the {MOST_PATTERN_ENTRIES} entry points a proposal reads as one public API, so the proposal leaves them out: to read the ones that are its API, name them in inputs.entrypoints"
            ))
        })
        .collect();
    let explicit = explicit || !capped.is_empty();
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
    // Exports of data or styles alone (`./package.json`) give the extractor no entry point, so none is proposed.
    if fixed.is_empty() && patterns.is_empty() {
        needs.push(need(format!(
            "its package.json exports no code, only data or styles (such as ./package.json), so the extractor finds no entry point by itself: {fix}"
        )));
    }
    needs.extend(unmatched);
    let mut subpaths = Vec::new();
    if needs.is_empty() {
        for (export, sources) in fixed.iter().zip(&found) {
            subpaths.extend(sources.files.iter().map(|file| (export.subpath.clone(), file.clone())));
        }
        subpaths.extend(expanded.iter().flat_map(|expansion| expansion.subpaths.iter().cloned()));
    }
    if explicit && needs.is_empty() {
        // Each subpath's condition branches, of which those reaching their own sources are entries, by label.
        let labelled = |branches: Vec<(&str, &[String], Vec<&str>)>| -> Vec<(String, String)> {
            let mut subpaths: Vec<&str> = Vec::new();
            for (subpath, _, _) in &branches {
                if !subpaths.contains(subpath) {
                    subpaths.push(subpath);
                }
            }
            let mut found: Vec<(String, String)> = Vec::new();
            for subpath in subpaths {
                let reached: Vec<&(&str, &[String], Vec<&str>)> = branches.iter().filter(|branch| branch.0 == subpath).collect();
                let sources: Vec<(&[String], BTreeSet<&str>)> = reached
                    .iter()
                    .map(|(_, conditions, files)| (*conditions, files.iter().copied().collect()))
                    .collect();
                for (label, (_, _, files)) in entries::labels(subpath, &sources).into_iter().zip(reached) {
                    if let Some(label) = label.filter(|label| !found.iter().any(|(other, _)| other == label)) {
                        found.push((label, files[0].to_owned()));
                    }
                }
            }
            found
        };
        let fixed: Vec<(&str, &[String], Vec<&str>)> = fixed
            .iter()
            .zip(&found)
            .map(|(export, sources)| {
                let files = sources.files.iter().map(String::as_str).collect();
                (export.subpath.as_str(), export.conditions.as_slice(), files)
            })
            .collect();
        let pairs: Vec<(&&Export, &Expansion)> = patterns.iter().zip(&expanded).collect();
        let concrete = labelled(
            pairs
                .iter()
                .flat_map(|(export, expansion)| {
                    expansion
                        .subpaths
                        .iter()
                        .map(|(subpath, file)| (subpath.as_str(), export.conditions.as_slice(), vec![file.as_str()]))
                })
                .collect(),
        );
        // A pattern export is one entry, its pattern, which the extractor expands as it expands the export's own: a
        // package exposing every module (`./*`) would otherwise list each, and report each declaration through every
        // module re-exporting it. That holds where each match is labelled with its export's conditions, as the
        // extractor labels a pattern entry's; otherwise its matches are listed, so the same API keeps its IDs.
        let compact: Vec<(String, String)> = pairs
            .iter()
            .filter(|(_, expansion)| !expansion.subpaths.is_empty())
            .map(|(export, expansion)| (export.label(), expansion.pattern.clone()))
            .collect();
        let expanded_compact: BTreeSet<(String, String)> = pairs
            .iter()
            .flat_map(|(export, expansion)| {
                expansion
                    .subpaths
                    .iter()
                    .map(|(subpath, file)| (entries::label(subpath, &export.conditions), file.clone()))
            })
            .collect();
        let faithful = expanded_compact.len() == concrete.len() && concrete.iter().all(|pair| expanded_compact.contains(pair));
        let mut entrypoints = Map::new();
        for (label, file) in labelled(fixed).into_iter().chain(if faithful { compact } else { concrete }) {
            entrypoints.entry(label).or_insert_with(|| json!(file));
        }
        inputs["entrypoints"] = Value::Object(entrypoints);
    }
    needs.extend(capped);
    // The modules a capped pattern reaches still say whether the package has an API to read.
    let entries = found
        .iter()
        .flat_map(|sources| sources.files.iter().cloned())
        .chain(
            expanded
                .iter()
                .flat_map(|expansion| expansion.subpaths.iter().map(|(_, file)| file.clone())),
        )
        .chain(reach.into_values().flatten())
        .collect();
    Some(Plan {
        inputs,
        needs,
        sources: covered.len(),
        entries,
        subpaths,
    })
}

/// The most entry points one pattern export may add to a proposal; past it, they are left for the person to name.
const MOST_PATTERN_ENTRIES: usize = 64;

/// The time a proposal sets when its project needs longer than `typescript-public-api`'s default: two minutes, for a
/// cold module cache, and a tenth of a second more for each source its tsconfig includes, in whole seconds up to the
/// most a definition may set. `None` when the default is enough, so the proposal leaves it to the default.
pub(super) fn timeout(sources: usize) -> Option<u64> {
    let milliseconds = 120_000 + 100 * u64::try_from(sources).unwrap_or(u64::MAX / 200);
    let milliseconds = milliseconds.div_ceil(1000).saturating_mul(1000).min(300_000);
    let default = crate::extractors::default_timeout_ms(super::EXTRACTOR).unwrap_or_default();
    (milliseconds > default).then_some(milliseconds)
}
