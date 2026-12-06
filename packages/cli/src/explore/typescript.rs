//! `typescript-public-api` proposals: one per package that declares its public API (`exports`, `types` or `typings`)
//! beside a tsconfig. Of its tsconfig files (and those a solution tsconfig references), the proposal reads the one
//! whose `include` covers its entry points, so a build-scripts tsconfig or a repository-wide solution isn't chosen.
//! When an entry point is build output that isn't committed and the tsconfig doesn't map it back to source, the
//! proposal names its source entry points, or says it needs them. A repository with no such package gets the
//! extractor's one proposal, marked as needing configuration. Each says when the repository's own TypeScript, which
//! the extractor uses, isn't installed or is TypeScript 7's native compiler without the compiler API.

use projections_extractor_sdk::without_bom;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

use super::{EXAMPLES, candidate, slug};

mod entries;
mod generated;
mod group;
mod imports;
mod plan;
mod prepare;

pub(super) use prepare::steps as prepare_steps;
pub(super) mod tsconfig;
mod versions;

use group::{Proposed, group};
use imports::{placeholder_module, unbuilt, workspace_packages};
use plan::{Package, plan, timeout};

pub(super) const EXTRACTOR: &str = "typescript-public-api";

/// The proposals for `files` (paths relative to the project in the repository at `root`), which the descriptor's
/// detection `pattern` matched `count` of; `tracked` is every file Git lists, generated and vendored ones too. The
/// packages' proposals, those that can share one picture as one ([`group`]).
pub(super) fn candidates(
    root: &Path,
    descriptor: &Value,
    files: &[String],
    tracked: &[String],
    authored: &[&Value],
    pattern: &str,
    count: usize,
) -> Vec<Value> {
    let project = crate::project::directory(root);
    let (proposed, empty) = packages(root, descriptor, files, tracked, authored);
    let mut found = group(descriptor, proposed);
    if found.is_empty() && empty == 0 {
        let basis = json!({
            "pattern": pattern,
            "count": count,
            "examples": files
                .iter()
                .filter(|file| file.rsplit('/').next().is_some_and(|name| name.starts_with("tsconfig") && name.ends_with(".json")))
                .take(EXAMPLES)
                .collect::<Vec<_>>(),
        });
        let mut proposal = candidate(descriptor, EXTRACTOR, basis, adopted(authored), descriptor["template"].clone());
        let mut needs = vec![json!({"kind": "configuration", "message":
            "no package declares its public API (exports, types or typings) beside a tsconfig.json: set inputs.tsconfig, or inputs.entrypoints"})];
        needs.extend(installed(&project, ""));
        proposal["needs"] = json!(needs);
        found.push(proposal);
    }
    found
}

/// Each package's own proposal: one per package that declares its public API beside a tsconfig; and how many packages
/// were left out because their entry points export nothing.
fn packages(root: &Path, descriptor: &Value, files: &[String], tracked: &[String], authored: &[&Value]) -> (Vec<Proposed>, usize) {
    let project = crate::project::directory(root);
    let listed: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let mut seen = std::collections::BTreeSet::new();
    let manifests: Vec<&String> = files
        .iter()
        .filter(|file| file.rsplit('/').next() == Some("package.json"))
        .collect();
    let depended = workspace_dependencies(&project, &manifests);
    let workspace = workspace_packages(&project, &manifests);
    // Packages left out because their entry points export nothing: the repository has an API, just none to read.
    let mut empty = 0;
    let found: Vec<Proposed> = manifests
        .into_iter()
        .filter_map(|manifest| {
            let directory = manifest.strip_suffix("package.json").unwrap_or_default().trim_end_matches('/');
            let text = json_text(&project.join(manifest))?;
            let value: Value = serde_json::from_str(&text).ok()?;
            if ["exports", "types", "typings"].iter().all(|field| value.get(*field).is_none()) {
                return None;
            }
            // A private package nothing in the repository depends on (an app, a test suite) has no API anyone imports.
            if value["private"] == true && !value["name"].as_str().is_some_and(|name| depended.contains(name)) {
                return None;
            }
            let (exports, skipped) = entries::exports(text.as_bytes(), directory);
            let package = Package {
                directory,
                manifest: &value,
                exports: &exports,
                skipped,
                tables: versions::Tables::of(text.as_bytes()),
                version: version(&project, directory),
            };
            let plan = plan(&project, files, &listed, &package)?;
            // Entry points that only say they are modules (`export {}`, for a package imported by deep paths) give
            // the extractor nothing to read, however long it takes.
            if !plan.entries.is_empty() && plan.entries.iter().all(|file| placeholder_module(&project, file)) {
                empty += 1;
                return None;
            }
            let name = value["name"]
                .as_str()
                .unwrap_or(if directory.is_empty() { "root" } else { directory });
            let id = unique(&mut seen, slug(name.rsplit('/').next().unwrap_or(name)), &slug(directory));
            let mut definition = descriptor["template"].clone();
            definition["id"] = json!(id);
            definition["title"] = json!(format!("{}: {name}", descriptor["title"].as_str().unwrap_or(EXTRACTOR)));
            definition["inputs"] = plan.inputs;
            if let Some(timeout) = timeout(plan.sources) {
                definition["execution"]["timeoutMs"] = json!(timeout);
            }
            let tsconfig = definition["inputs"]["tsconfig"].clone();
            // As `named::recount` counts it, before grouping, so an adopted package keeps its own proposal.
            let adopted = super::named::adopted_among(authored, &id, EXTRACTOR, &definition["inputs"]);
            let adopted = adopted.as_str();
            let basis = json!({"pattern": "**/package.json", "count": 1, "examples": [manifest], "file": manifest, "project": directory});
            let mut proposal = candidate(descriptor, &id, basis, adopted, definition);
            let mut needs: Vec<Value> = plan.needs;
            needs.extend(installed(&project, directory));
            needs.extend(unbuilt(&project, files, tracked, &workspace, directory, &value, tsconfig.as_str()));
            needs.extend(generated::ungenerated(&project, tracked, directory, &value, &plan.entries));
            proposal["needs"] = json!(needs);
            Some(Proposed {
                proposal,
                name: name.to_owned(),
                entries: plan.subpaths,
                sources: plan.sources,
            })
        })
        .collect();
    (found, empty)
}

/// The repository's packages that another of its packages depends on, in any kind of dependency: names a workspace
/// manifest declares and a different one depends on, never an installed package that happens to share a name.
fn workspace_dependencies(project: &Path, manifests: &[&String]) -> BTreeSet<String> {
    let read: Vec<Value> = manifests
        .iter()
        .filter_map(|manifest| serde_json::from_str::<Value>(&json_text(&project.join(manifest))?).ok())
        .collect();
    let names: BTreeSet<&str> = read.iter().filter_map(|value| value["name"].as_str()).collect();
    read.iter()
        .flat_map(|value| {
            let own = value["name"].as_str();
            ["dependencies", "devDependencies", "peerDependencies", "optionalDependencies"]
                .iter()
                .filter_map(|field| value[*field].as_object())
                .flat_map(|dependencies| dependencies.keys())
                .filter(|name| names.contains(name.as_str()) && Some(name.as_str()) != own)
                .cloned()
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The first of `<extractor>-<name>`, `<extractor>-<directory>`, `<extractor>-<directory>-2`, … not yet `seen`.
fn unique(seen: &mut std::collections::BTreeSet<String>, name: String, directory: &str) -> String {
    let mut candidates = [name, directory.to_owned()]
        .into_iter()
        .chain((2..).map(|number| format!("{directory}-{number}")))
        .map(|suffix| format!("{EXTRACTOR}-{suffix}"));
    loop {
        let id = candidates.next().unwrap_or_default();
        if seen.insert(id.clone()) {
            return id;
        }
    }
}

/// The text of the JSON file (a package manifest, a tsconfig) at `path`, as Node and the TypeScript compiler read it:
/// without a leading byte order mark. `None` when it can't be read as UTF-8.
fn json_text(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok().map(|text| without_bom(&text).to_owned())
}

fn adopted<'a>(authored: &[&'a Value]) -> Option<&'a str> {
    authored
        .iter()
        .find(|item| item["extractor"] == EXTRACTOR || item["id"] == EXTRACTOR)
        .and_then(|item| item["id"].as_str())
}

/// The version of the TypeScript compiler API the extractor would load for `directory`, else the oldest it supports.
fn version(project: &Path, directory: &str) -> [u32; 3] {
    let installed = |name: &str| {
        let manifest = package(project, directory, name)?;
        let mut parts = manifest["version"].as_str()?.split(['.', '-']).map(|part| part.parse::<u32>().ok());
        let major = parts.next()??;
        (major < 7).then(|| [major, parts.next().flatten().unwrap_or(0), parts.next().flatten().unwrap_or(0)])
    };
    installed("typescript")
        .or_else(|| installed("@typescript/typescript6"))
        .unwrap_or([5, 0, 0])
}

/// The manifest of `package` installed for `directory` (project-relative), found as Node resolves it.
pub(super) fn package(project: &Path, directory: &str, package: &str) -> Option<Value> {
    project
        .join(directory)
        .ancestors()
        .take_while(|ancestor| ancestor.starts_with(project))
        .find_map(|ancestor| json_text(&ancestor.join("node_modules").join(package).join("package.json")))
        .map(|text| serde_json::from_str(&text).unwrap_or(Value::Null))
}

/// Why the extractor can't load a compiler API in `directory` (project-relative), resolving packages from there as it
/// does: the repository's own `typescript` must be TypeScript 5 or 6; TypeScript 7 (or only its native compiler's
/// package) is the native compiler, which has no compiler API, and needs the TypeScript 6 API package, itself 5 or 6,
/// beside it; and without either, nothing is installed. A version that can't be read is taken as one that works.
pub(super) fn installed(project: &Path, directory: &str) -> Option<Value> {
    let major = |manifest: &Value| {
        manifest["version"]
            .as_str()
            .and_then(|version| version.split(['.', '-']).next()?.parse::<u32>().ok())
    };
    let works = |manifest: &Value| major(manifest).is_none_or(|major| (5..=6).contains(&major));
    let typescript = package(project, directory, "typescript");
    // The TypeScript 6 API package is a compiler API by itself.
    let api = package(project, directory, "@typescript/typescript6").is_some_and(|manifest| works(&manifest));
    match &typescript {
        Some(manifest) if works(manifest) => None,
        Some(manifest) if major(manifest).is_some_and(|major| major < 5) => Some(json!({"kind": "install", "message": format!(
            "the repository's TypeScript is {}, and the extractor reads TypeScript 5 or 6's compiler API: upgrade it",
            manifest["version"].as_str().unwrap_or_default())})),
        _ if api => None,
        Some(_) => Some(native(project, directory)),
        None if ["@typescript/native-preview", "@typescript/native"]
            .iter()
            .any(|name| package(project, directory, name).is_some()) =>
        {
            Some(native(project, directory))
        }
        None => Some(json!({"kind": "install", "message":
            format!("the repository's own TypeScript isn't installed: run {}", install_command(project, directory))})),
    }
}

/// The need of a repository whose TypeScript in `directory` is TypeScript 7's native compiler.
fn native(project: &Path, directory: &str) -> Value {
    json!({"kind": "install", "message": format!(
        "the repository's TypeScript is TypeScript 7's native compiler, which has no compiler API: add the TypeScript 6 API beside it, {}",
        add_command(project, directory, "@typescript/typescript6"))})
}

/// The command that adds `package` as a development dependency with the repository's package manager.
fn add_command(project: &Path, directory: &str, package: &str) -> String {
    match install_command(project, directory) {
        "bun install" => format!("bun add --dev {package}"),
        "pnpm install" => format!("pnpm add --save-dev --workspace-root {package}"),
        "yarn install" => format!("yarn add --dev {package}"),
        _ => format!("npm install --save-dev {package}"),
    }
}

/// The command that installs the dependencies of `directory` (project-relative) with the package manager the
/// repository uses: the nearest lockfile's, else the nearest `packageManager` field's, else npm's.
pub(super) fn install_command(project: &Path, directory: &str) -> &'static str {
    const LOCKFILES: [(&str, &str); 6] = [
        ("bun.lock", "bun install"),
        ("bun.lockb", "bun install"),
        ("pnpm-lock.yaml", "pnpm install"),
        ("yarn.lock", "yarn install"),
        ("package-lock.json", "npm ci"),
        ("npm-shrinkwrap.json", "npm ci"),
    ];
    let start = project.join(directory);
    let ancestors: Vec<&Path> = start.ancestors().take_while(|ancestor| ancestor.starts_with(project)).collect();
    let locked = ancestors.iter().find_map(|ancestor| {
        LOCKFILES
            .iter()
            .find(|(file, _)| ancestor.join(file).is_file())
            .map(|(_, command)| *command)
    });
    let declared = || {
        ancestors.iter().find_map(|ancestor| {
            let manifest: Value = serde_json::from_str(&json_text(&ancestor.join("package.json"))?).ok()?;
            let name = manifest["packageManager"].as_str()?.split('@').next()?;
            ["bun", "pnpm", "yarn", "npm"]
                .into_iter()
                .zip(["bun install", "pnpm install", "yarn install", "npm install"])
                .find(|(manager, _)| *manager == name)
                .map(|(_, command)| command)
        })
    };
    locked.or_else(declared).unwrap_or("npm install")
}

#[cfg(test)]
mod tests;
