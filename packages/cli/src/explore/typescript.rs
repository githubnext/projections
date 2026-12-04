//! `typescript-public-api` proposals: one per package that declares its public API (`exports`, `types` or `typings`)
//! beside a tsconfig. Of its tsconfig files (and those a solution tsconfig references), the proposal reads the one
//! whose `include` covers its entry points, so a build-scripts tsconfig or a repository-wide solution isn't chosen.
//! When an entry point is build output that isn't committed and the tsconfig doesn't map it back to source, the
//! proposal names its source entry points, or says it needs them. A repository with no such package gets the
//! extractor's one proposal, marked as needing configuration. Each says when the repository's own TypeScript, which
//! the extractor uses, isn't installed or is TypeScript 7's native compiler without the compiler API.

use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::Path;

use super::{EXAMPLES, candidate, slug};

mod entries;
mod tsconfig;

use entries::Export;
use tsconfig::Tsconfig;

pub(super) const EXTRACTOR: &str = "typescript-public-api";

/// The proposals for `files` (paths relative to the project in the repository at `root`), which the descriptor's
/// detection `pattern` matched `count` of.
pub(super) fn candidates(
    root: &Path,
    descriptor: &Value,
    files: &[String],
    authored: &[&Value],
    pattern: &str,
    count: usize,
) -> Vec<Value> {
    let project = crate::project::directory(root);
    let listed: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let mut seen = std::collections::BTreeSet::new();
    let mut found: Vec<Value> = files
        .iter()
        .filter(|file| file.rsplit('/').next() == Some("package.json"))
        .filter_map(|manifest| {
            let directory = manifest.strip_suffix("package.json").unwrap_or_default().trim_end_matches('/');
            let value: Value = serde_json::from_slice(&std::fs::read(project.join(manifest)).ok()?).ok()?;
            if ["exports", "types", "typings"].iter().all(|field| value.get(*field).is_none()) {
                return None;
            }
            let exports = entries::exports(&value, directory);
            let plan = plan(&project, files, &listed, directory, &value, &exports)?;
            let name = value["name"]
                .as_str()
                .unwrap_or(if directory.is_empty() { "root" } else { directory });
            let id = unique(&mut seen, slug(name.rsplit('/').next().unwrap_or(name)), &slug(directory));
            let mut definition = descriptor["template"].clone();
            definition["id"] = json!(id);
            definition["title"] = json!(format!("{}: {name}", descriptor["title"].as_str().unwrap_or(EXTRACTOR)));
            definition["inputs"] = plan.inputs;
            definition["execution"]["timeoutMs"] = json!(timeout(plan.sources));
            let tsconfig = definition["inputs"]["tsconfig"].clone();
            let adopted = authored
                .iter()
                .find(|item| item["id"] == id.as_str() || (item["extractor"] == EXTRACTOR && item["inputs"]["tsconfig"] == tsconfig))
                .and_then(|item| item["id"].as_str());
            let basis = json!({"pattern": "**/package.json", "count": 1, "examples": [manifest], "file": manifest});
            let mut proposal = candidate(descriptor, &id, basis, adopted, definition);
            let mut needs: Vec<Value> = plan.needs;
            needs.extend(installed(&project, directory));
            proposal["needs"] = json!(needs);
            Some(proposal)
        })
        .collect();
    if found.is_empty() {
        let basis = json!({
            "pattern": pattern,
            "count": count,
            "examples": files.iter().filter(|file| file.ends_with("tsconfig.json")).take(EXAMPLES).collect::<Vec<_>>(),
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

/// What a package's proposal reads (`inputs`), what it still needs, and how many sources its tsconfig includes.
struct Plan {
    inputs: Value,
    needs: Vec<Value>,
    sources: usize,
}

/// The time a proposal gets: two minutes, for a cold module cache, and a tenth of a second more for each source its
/// tsconfig includes, in whole seconds up to the most a definition may set.
fn timeout(sources: usize) -> u64 {
    let milliseconds = 120_000 + 100 * u64::try_from(sources).unwrap_or(u64::MAX / 200);
    milliseconds.div_ceil(1000).saturating_mul(1000).min(300_000)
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

/// The source of each export a tsconfig's program has: committed, or built from a source it covers.
fn sources(config: &Tsconfig, listed: &BTreeSet<&str>, covered: &[&String], exports: &[Export]) -> Vec<Option<String>> {
    exports
        .iter()
        .map(|export| {
            export.targets.iter().find_map(|target| {
                entries::committed(listed, target).or_else(|| {
                    config
                        .sources_of(target, covered)
                        .into_iter()
                        .find(|source| listed.contains(source.as_str()))
                })
            })
        })
        .collect()
}

/// The tsconfig a package's proposal reads, and its entry points when the tsconfig alone doesn't lead the extractor
/// to them: the one covering the most entry points, then including the fewest tests, then `tsconfig.json`.
fn plan(project: &Path, files: &[String], listed: &BTreeSet<&str>, directory: &str, manifest: &Value, exports: &[Export]) -> Option<Plan> {
    let fixed: Vec<Export> = exports.iter().filter(|export| !export.wildcard()).cloned().collect();
    let (_, config, sources, covered) = tsconfigs(project, files, directory)
        .into_iter()
        .filter(|config| !config.solution())
        .map(|config| {
            let covered = config.covers(files);
            let sources = sources(&config, listed, &covered, &fixed);
            let reached = sources.iter().flatten().filter(|source| covered.contains(source)).count();
            let tests = covered.iter().filter(|file| test(file)).count();
            let named = config.path.rsplit('/').next() == Some("tsconfig.json");
            ((reached, std::cmp::Reverse(tests), named), config, sources, covered)
        })
        .max_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.path.cmp(&a.1.path)))?;
    let mut inputs = json!({"tsconfig": config.path});
    let typed = manifest.get("typesVersions").is_some();
    // An entry point the tsconfig neither has nor maps is named by its source, when one is where convention puts it.
    let mut entrypoints = Map::new();
    let mut missing = Vec::new();
    let mut explicit = false;
    for (export, source) in fixed.iter().zip(sources) {
        let source = match source {
            Some(source) => {
                explicit |= !covered.contains(&&source);
                Some(source)
            }
            None if typed => None,
            None => {
                let conventional = export
                    .targets
                    .iter()
                    .find_map(|target| entries::conventional(listed, directory, target));
                explicit |= conventional.is_some();
                if conventional.is_none() {
                    missing.extend(export.targets.first().cloned());
                }
                conventional
            }
        };
        if let Some(source) = source {
            entrypoints.insert(export.subpath.clone(), json!(source));
        }
    }
    let mut needs = Vec::new();
    if !missing.is_empty() || (explicit && fixed.len() < exports.len()) {
        needs.push(json!({"kind": "configuration", "message": format!(
            "its entry point {} isn't committed, and {} doesn't build it from a source file it includes: set inputs.entrypoints to its source files",
            missing.first().or_else(|| fixed.first().and_then(|export| export.targets.first())).map_or("", String::as_str),
            config.path)}));
    } else if explicit {
        inputs["entrypoints"] = Value::Object(entrypoints);
    }
    Some(Plan {
        inputs,
        needs,
        sources: covered.len(),
    })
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

fn adopted<'a>(authored: &[&'a Value]) -> Option<&'a str> {
    authored
        .iter()
        .find(|item| item["extractor"] == EXTRACTOR || item["id"] == EXTRACTOR)
        .and_then(|item| item["id"].as_str())
}

/// The manifest of `package` installed for `directory` (project-relative), found as Node resolves it.
fn package(project: &Path, directory: &str, package: &str) -> Option<Value> {
    project
        .join(directory)
        .ancestors()
        .take_while(|ancestor| ancestor.starts_with(project))
        .find_map(|ancestor| std::fs::read(ancestor.join("node_modules").join(package).join("package.json")).ok())
        .map(|bytes| serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

/// Why the extractor can't run yet in `directory` (project-relative): the repository's own `typescript` isn't installed
/// there or above it, as Node resolves it, or it is TypeScript 7's native compiler, which has no compiler API, without
/// the TypeScript 6 API package beside it.
fn installed(project: &Path, directory: &str) -> Option<Value> {
    let typescript = package(project, directory, "typescript");
    let native = typescript
        .as_ref()
        .and_then(|manifest| manifest["version"].as_str())
        .and_then(|version| version.split('.').next()?.parse::<u32>().ok())
        .is_some_and(|major| major >= 7)
        || (typescript.is_none()
            && ["@typescript/native-preview", "@typescript/native"]
                .iter()
                .any(|name| package(project, directory, name).is_some()));
    if native {
        return package(project, directory, "@typescript/typescript6").is_none().then(|| {
            json!({"kind": "install", "message": format!(
                "the repository's TypeScript is TypeScript 7's native compiler, which has no compiler API: add the TypeScript 6 API beside it, {}",
                add_command(project, directory, "@typescript/typescript6"))})
        });
    }
    typescript.is_none().then(|| {
        json!({"kind": "install", "message":
            format!("the repository's own TypeScript isn't installed: run {}", install_command(project, directory))})
    })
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
fn install_command(project: &Path, directory: &str) -> &'static str {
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
            let manifest: Value = serde_json::from_slice(&std::fs::read(ancestor.join("package.json")).ok()?).ok()?;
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
mod tests {
    use super::*;

    #[test]
    fn every_proposal_has_its_own_id() {
        let mut seen = std::collections::BTreeSet::new();
        let ids: Vec<String> = [("sdk", "a"), ("sdk", "b"), ("b", "c"), ("b", "c")]
            .iter()
            .map(|(name, directory)| unique(&mut seen, (*name).to_owned(), directory))
            .collect();
        assert_eq!(
            ids,
            [
                "typescript-public-api-sdk",
                "typescript-public-api-b",
                "typescript-public-api-c",
                "typescript-public-api-c-2"
            ]
        );
    }

    #[test]
    fn a_package_that_declares_its_api_beside_a_tsconfig_is_proposed_with_it() {
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("package.json", r#"{"name": "repo", "private": true}"#);
        write("tsconfig.json", "{}");
        write(
            "packages/sdk/package.json",
            r#"{"name": "@acme/sdk", "exports": {".": "./src/index.js"}}"#,
        );
        write("packages/sdk/tsconfig.json", "{}");
        write("packages/sdk/src/index.ts", "export const sdk = 1;");
        write("packages/app/package.json", r#"{"name": "app"}"#);
        write("packages/app/tsconfig.json", "{}");
        write("node_modules/typescript/package.json", "{}");
        let files: Vec<String> = [
            "package.json",
            "tsconfig.json",
            "packages/sdk/package.json",
            "packages/sdk/tsconfig.json",
            "packages/sdk/src/index.ts",
            "packages/app/package.json",
            "packages/app/tsconfig.json",
        ]
        .map(str::to_owned)
        .into();
        let descriptor = crate::extractors::catalog()["extractors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == EXTRACTOR)
            .unwrap()
            .clone();
        let found = candidates(root.path(), &descriptor, &files, &[], "**/tsconfig.json", 3);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0]["id"], "typescript-public-api-sdk");
        assert_eq!(found[0]["definition"]["inputs"], json!({"tsconfig": "packages/sdk/tsconfig.json"}));
        assert_eq!(found[0]["needs"], json!([]));
        // Without TypeScript installed it says so; without a declared API, it needs configuration.
        std::fs::remove_dir_all(root.path().join("node_modules")).unwrap();
        let found = candidates(root.path(), &descriptor, &files, &[], "**/tsconfig.json", 3);
        assert_eq!(found[0]["needs"][0]["kind"], "install");
        assert_eq!(
            found[0]["needs"][0]["message"],
            "the repository's own TypeScript isn't installed: run npm install"
        );
        let bare: Vec<String> = files.iter().filter(|file| !file.contains("sdk")).cloned().collect();
        let found = candidates(root.path(), &descriptor, &bare, &[], "**/tsconfig.json", 2);
        assert_eq!(found[0]["id"], EXTRACTOR);
        let kinds: Vec<&Value> = found[0]["needs"].as_array().unwrap().iter().map(|need| &need["kind"]).collect();
        assert_eq!(kinds, [&json!("configuration"), &json!("install")]);
    }

    /// A repository of `files` (path and text) in a temporary directory, with TypeScript installed.
    fn repository(files: &[(&str, &str)]) -> (tempfile::TempDir, Vec<String>) {
        let root = tempfile::tempdir().unwrap();
        for (path, text) in files
            .iter()
            .chain(&[("node_modules/typescript/package.json", r#"{"version": "5.9.3"}"#)])
        {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let listed = files.iter().map(|(path, _)| (*path).to_owned()).collect();
        (root, listed)
    }

    fn proposals(root: &Path, files: &[String]) -> Vec<Value> {
        let descriptor = crate::extractors::catalog()["extractors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == EXTRACTOR)
            .unwrap()
            .clone();
        candidates(root, &descriptor, files, &[], "**/tsconfig.json", 1)
    }

    #[test]
    fn the_tsconfig_that_includes_the_entry_points_is_chosen() {
        let options = r#""compilerOptions": {"strict": true}"#;
        let scripts = format!(r#"{{{options}, "include": ["scripts"]}}"#);
        let build = r#"{ // the build
            "extends": "./tsconfig.base.json", "include": ["src"], "exclude": ["src/**/*.test.ts"],}"#;
        let (root, files) = repository(&[
            (
                "packages/api/package.json",
                r#"{"name": "@acme/api", "exports": {".": "./src/index.ts"}}"#,
            ),
            ("packages/api/tsconfig.json", &scripts),
            ("packages/api/tsconfig.base.json", r#"{"compilerOptions": {"strict": true}}"#),
            ("packages/api/tsconfig.build.json", build),
            ("packages/api/src/index.ts", "export const api = 1;"),
            ("packages/api/src/index.test.ts", ""),
            ("packages/api/scripts/release.ts", ""),
            // A solution tsconfig stands for the projects it references.
            ("packages/web/package.json", r#"{"name": "web", "types": "./src/main.ts"}"#),
            (
                "packages/web/tsconfig.json",
                r#"{"files": [], "references": [{"path": "./tsconfig.lib.json"}, {"path": "./tsconfig.spec.json"}]}"#,
            ),
            (
                "packages/web/tsconfig.lib.json",
                r#"{"include": ["src/**/*.ts"], "exclude": ["src/**/*.spec.ts"]}"#,
            ),
            ("packages/web/tsconfig.spec.json", r#"{"include": ["src/**/*.spec.ts"]}"#),
            ("packages/web/src/main.ts", "export const web = 1;"),
            ("packages/web/src/main.spec.ts", ""),
        ]);
        let found = proposals(root.path(), &files);
        let inputs: Vec<&Value> = found.iter().map(|proposal| &proposal["definition"]["inputs"]).collect();
        assert_eq!(
            inputs,
            [
                &json!({"tsconfig": "packages/api/tsconfig.build.json"}),
                &json!({"tsconfig": "packages/web/tsconfig.lib.json"}),
            ]
        );
        assert!(found.iter().all(|proposal| proposal["needs"] == json!([])), "{found:?}");
    }

    #[test]
    fn unbuilt_entry_points_are_traced_to_their_sources_or_needed() {
        let (root, files) = repository(&[
            // The tsconfig builds `dist` from `src`: the extractor maps it.
            (
                "packages/mapped/package.json",
                r#"{"name": "mapped", "exports": {".": {"types": "./dist/index.d.mts"}, "./package.json": "./package.json"}}"#,
            ),
            (
                "packages/mapped/tsconfig.json",
                r#"{"compilerOptions": {"outDir": "dist", "rootDir": "src"}}"#,
            ),
            ("packages/mapped/src/index.ts", ""),
            // A bundler builds it: the source is where convention puts it, named for the person adopting it to check.
            (
                "packages/bundled/package.json",
                r#"{"name": "bundled", "exports": {".": {"types": "./dist/types/index.d.ts"}, "./client": "./dist/client.mjs"}}"#,
            ),
            ("packages/bundled/tsconfig.json", r#"{"include": ["src"]}"#),
            ("packages/bundled/src/index.ts", ""),
            ("packages/bundled/src/client.ts", ""),
            // Nothing says where it comes from.
            ("packages/lost/package.json", r#"{"name": "lost", "types": "./dist/index.d.ts"}"#),
            ("packages/lost/tsconfig.json", r#"{"include": ["lib"]}"#),
            ("packages/lost/lib/main.ts", ""),
        ]);
        let found = proposals(root.path(), &files);
        let by = |id: &str| found.iter().find(|proposal| proposal["id"] == id).unwrap();
        assert_eq!(
            by("typescript-public-api-mapped")["definition"]["inputs"],
            json!({"tsconfig": "packages/mapped/tsconfig.json"})
        );
        assert_eq!(
            by("typescript-public-api-bundled")["definition"]["inputs"],
            json!({"tsconfig": "packages/bundled/tsconfig.json", "entrypoints": {
                ".": "packages/bundled/src/index.ts", "./client": "packages/bundled/src/client.ts"}})
        );
        let lost = by("typescript-public-api-lost");
        assert_eq!(lost["definition"]["inputs"], json!({"tsconfig": "packages/lost/tsconfig.json"}));
        assert_eq!(lost["needs"][0]["kind"], "configuration");
        assert!(
            lost["needs"][0]["message"]
                .as_str()
                .unwrap()
                .contains("packages/lost/dist/index.d.ts"),
            "{lost:?}"
        );
    }

    #[test]
    fn a_larger_package_gets_longer() {
        assert_eq!(timeout(0), 120_000);
        assert_eq!(timeout(1234), 244_000);
        assert_eq!(timeout(5000), 300_000);
        let (root, files) = repository(&[
            ("package.json", r#"{"name": "app", "types": "./index.ts"}"#),
            ("tsconfig.json", "{}"),
            ("index.ts", ""),
        ]);
        assert_eq!(proposals(root.path(), &files)[0]["definition"]["execution"]["timeoutMs"], 121_000);
    }

    #[test]
    fn typescript_7_needs_the_typescript_6_api() {
        let (root, files) = repository(&[
            ("package.json", r#"{"name": "app", "types": "./index.ts"}"#),
            ("tsconfig.json", "{}"),
            ("index.ts", ""),
            ("pnpm-lock.yaml", ""),
        ]);
        std::fs::write(root.path().join("node_modules/typescript/package.json"), r#"{"version": "7.0.1"}"#).unwrap();
        let needs = &proposals(root.path(), &files)[0]["needs"];
        assert_eq!(needs[0]["kind"], "install");
        assert_eq!(
            needs[0]["message"],
            "the repository's TypeScript is TypeScript 7's native compiler, which has no compiler API: add the TypeScript 6 API beside it, pnpm add --save-dev --workspace-root @typescript/typescript6"
        );
        std::fs::create_dir_all(root.path().join("node_modules/@typescript/typescript6")).unwrap();
        std::fs::write(root.path().join("node_modules/@typescript/typescript6/package.json"), "{}").unwrap();
        assert_eq!(proposals(root.path(), &files)[0]["needs"], json!([]));
    }

    #[test]
    fn the_install_hint_names_the_repository_package_manager() {
        let root = tempfile::tempdir().unwrap();
        let project = root.path();
        std::fs::create_dir_all(project.join("packages/sdk")).unwrap();
        assert_eq!(install_command(project, "packages/sdk"), "npm install");
        std::fs::write(project.join("package.json"), r#"{"packageManager": "pnpm@9.0.0"}"#).unwrap();
        assert_eq!(install_command(project, "packages/sdk"), "pnpm install");
        // A lockfile outranks the field, and the nearest one wins.
        std::fs::write(project.join("bun.lock"), "{}").unwrap();
        assert_eq!(install_command(project, "packages/sdk"), "bun install");
        std::fs::write(project.join("packages/sdk/package-lock.json"), "{}").unwrap();
        assert_eq!(install_command(project, "packages/sdk"), "npm ci");
        assert_eq!(install_command(project, ""), "bun install");
    }
}
