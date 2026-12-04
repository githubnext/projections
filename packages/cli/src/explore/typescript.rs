//! `typescript-public-api` proposals: one per package that declares its public API (`exports`, `types` or `typings`)
//! beside a tsconfig. Of its tsconfig files (and those a solution tsconfig references), the proposal reads the one
//! whose `include` covers its entry points, so a build-scripts tsconfig or a repository-wide solution isn't chosen.
//! When an entry point is build output that isn't committed and the tsconfig doesn't map it back to source, the
//! proposal names its source entry points, or says it needs them. A repository with no such package gets the
//! extractor's one proposal, marked as needing configuration. Each says when the repository's own TypeScript, which
//! the extractor uses, isn't installed or is TypeScript 7's native compiler without the compiler API.

use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

use super::{EXAMPLES, candidate, slug};

mod entries;
mod plan;
mod tsconfig;
mod versions;

use plan::{Package, plan, timeout};

pub(super) const EXTRACTOR: &str = "typescript-public-api";

/// The proposals for `files` (paths relative to the project in the repository at `root`), which the descriptor's
/// detection `pattern` matched `count` of: the packages' proposals, those that can share one picture as one ([`group`]).
pub(super) fn candidates(
    root: &Path,
    descriptor: &Value,
    files: &[String],
    authored: &[&Value],
    pattern: &str,
    count: usize,
) -> Vec<Value> {
    let project = crate::project::directory(root);
    let mut found = group(descriptor, packages(root, descriptor, files, authored));
    if found.is_empty() {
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

/// Each package's own proposal: one per package that declares its public API beside a tsconfig.
fn packages(root: &Path, descriptor: &Value, files: &[String], authored: &[&Value]) -> Vec<Proposed> {
    let project = crate::project::directory(root);
    let listed: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let mut seen = std::collections::BTreeSet::new();
    let manifests: Vec<&String> = files
        .iter()
        .filter(|file| file.rsplit('/').next() == Some("package.json"))
        .collect();
    let depended = workspace_dependencies(&project, &manifests);
    manifests
        .into_iter()
        .filter_map(|manifest| {
            let directory = manifest.strip_suffix("package.json").unwrap_or_default().trim_end_matches('/');
            let text = std::fs::read(project.join(manifest)).ok()?;
            let value: Value = serde_json::from_slice(&text).ok()?;
            if ["exports", "types", "typings"].iter().all(|field| value.get(*field).is_none()) {
                return None;
            }
            // A private package nothing in the repository depends on (an app, a test suite) has no API anyone imports.
            if value["private"] == true && !value["name"].as_str().is_some_and(|name| depended.contains(name)) {
                return None;
            }
            let (exports, skipped) = entries::exports(&value, directory);
            let package = Package {
                directory,
                manifest: &value,
                exports: &exports,
                skipped,
                tables: versions::Tables::of(&text),
                version: version(&project, directory),
            };
            let plan = plan(&project, files, &listed, &package)?;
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
            let basis = json!({"pattern": "**/package.json", "count": 1, "examples": [manifest], "file": manifest, "project": directory});
            let mut proposal = candidate(descriptor, &id, basis, adopted, definition);
            let mut needs: Vec<Value> = plan.needs;
            needs.extend(installed(&project, directory));
            proposal["needs"] = json!(needs);
            Some(Proposed {
                proposal,
                name: name.to_owned(),
                entries: plan.entries,
                sources: plan.sources,
            })
        })
        .collect()
}

/// A package's proposal, with what grouping it with others needs: its package's name, its entry points' sources
/// (subpath and file) and how many sources its tsconfig includes.
struct Proposed {
    proposal: Value,
    name: String,
    entries: Vec<(String, String)>,
    sources: usize,
}

/// The packages' proposals, those that can share one picture as one proposal: the extractor reads several packages at
/// once (`inputs.tsconfigs`, with one subpath map per package in `inputs.entrypoints` when any needs entry points), so
/// a monorepo's packages are one extraction per revision rather than one each. A package that is adopted, needs
/// configuration first, has no entry points to name, or shares another's name keeps its own proposal.
fn group(descriptor: &Value, proposed: Vec<Proposed>) -> Vec<Value> {
    let mut names = BTreeSet::new();
    let grouped: Vec<bool> = proposed
        .iter()
        .map(|item| {
            let configured = item.proposal["needs"]
                .as_array()
                .into_iter()
                .flatten()
                .all(|need| need["kind"] != "configuration");
            item.proposal["adopted"].is_null() && configured && !item.entries.is_empty() && names.insert(item.name.clone())
        })
        .collect();
    if grouped.iter().filter(|grouped| **grouped).count() < 2 {
        return proposed.into_iter().map(|item| item.proposal).collect();
    }
    let (members, rest): (Vec<_>, Vec<_>) = proposed.into_iter().zip(grouped).partition(|(_, grouped)| *grouped);
    let members: Vec<Proposed> = members.into_iter().map(|(item, _)| item).collect();
    fn inputs(item: &Proposed) -> &Value {
        &item.proposal["definition"]["inputs"]
    }
    let tsconfigs: Vec<&Value> = members.iter().map(|item| &inputs(item)["tsconfig"]).collect();
    // Without entry points the extractor finds each package's own, as each package's proposal would; with any, each
    // package names its own, since entry points replace finding them. A root package's tsconfig selects every package
    // its program reaches, so it names them too.
    let explicit = members
        .iter()
        .any(|item| inputs(item).get("entrypoints").is_some() || item.proposal["basis"]["project"] == "");
    let mut definition = descriptor["template"].clone();
    definition["id"] = json!(EXTRACTOR);
    definition["title"] = json!(format!(
        "{}: {} packages",
        descriptor["title"].as_str().unwrap_or(EXTRACTOR),
        members.len()
    ));
    definition["inputs"] = json!({"tsconfigs": tsconfigs});
    if explicit {
        definition["inputs"]["entrypoints"] = json!(members.iter().flat_map(|item| maps(&item.entries)).collect::<Vec<_>>());
    }
    definition["execution"]["timeoutMs"] = json!(timeout(members.iter().map(|item| item.sources).sum()));
    let manifests: Vec<&Value> = members.iter().map(|item| &item.proposal["basis"]["file"]).collect();
    let basis = json!({
        "pattern": "**/package.json",
        "count": members.len(),
        "examples": manifests.iter().take(EXAMPLES).collect::<Vec<_>>(),
        "packages": members.iter().map(|item| json!({"name": item.name, "project": item.proposal["basis"]["project"]})).collect::<Vec<_>>(),
    });
    let mut proposal = candidate(descriptor, EXTRACTOR, basis, None, definition);
    let mut needs: Vec<Value> = Vec::new();
    for need in members
        .iter()
        .flat_map(|item| item.proposal["needs"].as_array().into_iter().flatten())
    {
        if !needs.contains(need) {
            needs.push(need.clone());
        }
    }
    proposal["needs"] = json!(needs);
    std::iter::once(proposal)
        .chain(rest.into_iter().map(|(item, _)| item.proposal))
        .collect()
}

/// A package's entry points as subpath maps: as few as name each of a subpath's sources once.
fn maps(entries: &[(String, String)]) -> Vec<Value> {
    let mut maps: Vec<serde_json::Map<String, Value>> = Vec::new();
    for (subpath, file) in entries {
        match maps.iter_mut().find(|map| !map.contains_key(subpath)) {
            Some(map) => {
                map.insert(subpath.clone(), json!(file));
            }
            None => maps.push(std::iter::once((subpath.clone(), json!(file))).collect()),
        }
    }
    maps.into_iter().map(Value::Object).collect()
}

/// The repository's packages that another of its packages depends on, in any kind of dependency: names a workspace
/// manifest declares and a different one depends on, never an installed package that happens to share a name.
fn workspace_dependencies(project: &Path, manifests: &[&String]) -> BTreeSet<String> {
    let read: Vec<Value> = manifests
        .iter()
        .filter_map(|manifest| serde_json::from_slice::<Value>(&std::fs::read(project.join(manifest)).ok()?).ok())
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
    // The TypeScript 6 API package is a compiler API by itself.
    let api = package(project, directory, "@typescript/typescript6").is_some();
    (typescript.is_none() && !api).then(|| {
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

    fn descriptor() -> Value {
        crate::extractors::catalog()["extractors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == EXTRACTOR)
            .unwrap()
            .clone()
    }

    /// Each package's own proposal, before [`group`] makes those that can share one picture one.
    fn proposals(root: &Path, files: &[String]) -> Vec<Value> {
        packages(root, &descriptor(), files, &[])
            .into_iter()
            .map(|item| item.proposal)
            .collect()
    }

    #[test]
    fn packages_that_can_share_a_picture_are_one_proposal() {
        let compiler = r#"{"compilerOptions": {"outDir": "dist", "rootDir": "src"}}"#;
        let mut files = vec![
            // Found by the extractor itself, from its exports.
            (
                "packages/plain/package.json",
                r#"{"name": "@acme/plain", "exports": {".": "./src/index.ts"}}"#,
            ),
            ("packages/plain/tsconfig.json", "{}"),
            ("packages/plain/src/index.ts", "export const plain = 1;"),
            // Needs its entry points named, as unbuilt output, with a second subpath.
            (
                "packages/built/package.json",
                r#"{"name": "@acme/built", "exports": {".": "./dist/index.js", "./extra": "./dist/extra.js"}}"#,
            ),
            ("packages/built/tsconfig.json", compiler),
            ("packages/built/src/index.ts", "export const built = 1;"),
            ("packages/built/src/extra.ts", "export const extra = 1;"),
            // Needs configuration first, so it keeps its own proposal.
            ("packages/lost/package.json", r#"{"name": "lost", "types": "./dist/index.d.ts"}"#),
            ("packages/lost/tsconfig.json", r#"{"include": ["lib"]}"#),
            ("packages/lost/lib/main.ts", ""),
        ];
        let (root, mut listed) = repository(&files);
        listed.sort();
        let found = candidates(root.path(), &descriptor(), &listed, &[], "**/tsconfig.json", 3);
        let ids: Vec<&str> = found.iter().map(|candidate| candidate["id"].as_str().unwrap()).collect();
        assert_eq!(ids, [EXTRACTOR, "typescript-public-api-lost"]);
        let group = &found[0];
        assert_eq!(group["title"], "TypeScript public API: 2 packages");
        // Each package names its own entry points, since naming any replaces finding the others'.
        assert_eq!(
            group["definition"]["inputs"],
            json!({
                "tsconfigs": ["packages/built/tsconfig.json", "packages/plain/tsconfig.json"],
                "entrypoints": [
                    {".": "packages/built/src/index.ts", "./extra": "packages/built/src/extra.ts"},
                    {".": "packages/plain/src/index.ts"},
                ],
            })
        );
        assert_eq!(
            group["basis"]["packages"],
            json!([{"name": "@acme/built", "project": "packages/built"}, {"name": "@acme/plain", "project": "packages/plain"}])
        );
        assert_eq!(group["needs"], json!([]));
        assert!(crate::explore::text(&found).contains("2 packages in one picture"));

        // Packages the extractor finds by itself are read from their tsconfigs alone.
        files.retain(|(path, _)| !path.starts_with("packages/built"));
        files.push((
            "packages/other/package.json",
            r#"{"name": "@acme/other", "types": "./src/main.ts"}"#,
        ));
        files.push(("packages/other/tsconfig.json", "{}"));
        files.push(("packages/other/src/main.ts", "export const other = 1;"));
        let (root, mut listed) = repository(&files);
        listed.sort();
        let found = candidates(root.path(), &descriptor(), &listed, &[], "**/tsconfig.json", 3);
        assert_eq!(
            found[0]["definition"]["inputs"],
            json!({"tsconfigs": ["packages/other/tsconfig.json", "packages/plain/tsconfig.json"]})
        );

        // An adopted package keeps its own proposal, leaving one package, which isn't a group.
        let adopted = json!({"id": "plain", "extractor": EXTRACTOR, "inputs": {"tsconfig": "packages/plain/tsconfig.json"}});
        let found = candidates(root.path(), &descriptor(), &listed, &[&adopted], "**/tsconfig.json", 3);
        let ids: Vec<&str> = found.iter().map(|candidate| candidate["id"].as_str().unwrap()).collect();
        assert_eq!(
            ids,
            [
                "typescript-public-api-lost",
                "typescript-public-api-other",
                "typescript-public-api-plain"
            ]
        );
    }

    #[test]
    fn a_subpath_with_several_sources_takes_as_many_maps() {
        let entries = [(".", "a.ts"), ("./x", "x.ts"), (".", "b.ts")].map(|(subpath, file)| (subpath.to_owned(), file.to_owned()));
        assert_eq!(maps(&entries), [json!({".": "a.ts", "./x": "x.ts"}), json!({".": "b.ts"})]);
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
            json!({"tsconfig": "packages/mapped/tsconfig.json", "entrypoints": {".": "packages/mapped/src/index.ts"}})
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
    fn entry_points_are_named_only_when_one_file_stands_for_each() {
        let (root, files) = repository(&[
            // A committed script and its typed source: the source the tsconfig includes is the entry point.
            (
                "packages/both/package.json",
                r#"{"name": "both", "exports": {".": "./index.js", "./extra": "./dist/extra.d.ts"}}"#,
            ),
            ("packages/both/tsconfig.json", r#"{"include": ["*.ts", "src"]}"#),
            ("packages/both/index.js", ""),
            ("packages/both/index.ts", ""),
            ("packages/both/src/extra.ts", ""),
            // Two conditions with their own sources can't be one entry point.
            (
                "packages/dual/package.json",
                r#"{"name": "dual", "exports": {".": {"import": "./dist/esm.mjs", "require": "./dist/cjs.cjs"}}}"#,
            ),
            ("packages/dual/tsconfig.json", r#"{"include": ["src"]}"#),
            ("packages/dual/src/esm.mts", ""),
            ("packages/dual/src/cjs.cts", ""),
            // A `typesVersions` table for other compilers maps nothing.
            (
                "packages/versioned/package.json",
                r#"{"name": "versioned", "types": "./dist/index.d.ts", "typesVersions": {"<4.0": {"*": ["lib/*"]}}}"#,
            ),
            ("packages/versioned/tsconfig.json", r#"{"include": ["lib"]}"#),
            ("packages/versioned/lib/index.ts", ""),
            // A pattern of output that no committed file matches.
            (
                "packages/pattern/package.json",
                r#"{"name": "pattern", "exports": {"./*": "./dist/*.js"}}"#,
            ),
            ("packages/pattern/tsconfig.json", r#"{"include": ["lib"]}"#),
            ("packages/pattern/lib/one.ts", ""),
        ]);
        let found = proposals(root.path(), &files);
        let by = |id: &str| found.iter().find(|proposal| proposal["id"] == id).unwrap();
        assert_eq!(
            by("typescript-public-api-both")["definition"]["inputs"]["entrypoints"],
            json!({".": "packages/both/index.ts", "./extra": "packages/both/src/extra.ts"})
        );
        for (id, words) in [
            ("dual", "has several sources"),
            ("versioned", "isn't committed"),
            ("pattern", "matches no committed source"),
        ] {
            let proposal = by(&format!("typescript-public-api-{id}"));
            assert!(proposal["definition"]["inputs"].get("entrypoints").is_none(), "{proposal}");
            assert!(proposal["needs"][0]["message"].as_str().unwrap().contains(words), "{proposal}");
        }
    }

    #[test]
    fn proposals_name_entry_points_the_extractor_would_not_find_by_itself() {
        let src = r#"{"include": ["src"]}"#;
        let (root, files) = repository(&[
            // `typesVersions` outranks the `src/` convention.
            (
                "versions/package.json",
                r#"{"name": "versions", "types": "./dist/index.d.ts", "typesVersions": {"^5.0": {"dist/index.d.ts": ["lib/public.ts"]}}}"#,
            ),
            ("versions/tsconfig.json", r#"{"include": ["lib", "src"]}"#),
            ("versions/lib/public.ts", ""),
            ("versions/src/index.ts", ""),
            // One condition without a source is a need, not a partial map.
            (
                "partial/package.json",
                r#"{"name": "partial", "exports": {".": {"import": "./src/esm.ts", "require": "./dist/cjs.cjs"}}}"#,
            ),
            ("partial/tsconfig.json", src),
            ("partial/src/esm.ts", ""),
            // A data export the extractor would read, and a declaration name only an entry point maps to its source.
            (
                "data/package.json",
                r#"{"name": "data", "types": "./src/index.d.ts", "exports": {".": "./src/index.d.ts", "./package.json": "./package.json"}}"#,
            ),
            ("data/tsconfig.json", src),
            ("data/src/index.ts", ""),
            // A pattern of sources the tsconfig includes needs nothing; one of output is expanded.
            ("pattern/package.json", r#"{"name": "pattern", "exports": {"./*": "./src/*.ts"}}"#),
            ("pattern/tsconfig.json", r#"{"include": ["scripts"]}"#),
            ("pattern/tsconfig.build.json", src),
            ("pattern/src/one.ts", "export const one = 1;"),
            ("pattern/scripts/release.ts", ""),
            ("output/package.json", r#"{"name": "output", "exports": {"./*": "./src/*.js"}}"#),
            ("output/tsconfig.json", src),
            ("output/src/one.ts", "export const one = 1;"),
            ("output/src/global.d.ts", "interface Window { custom: string }"),
            // A composite project's output mirrors its own directory.
            (
                "composite/package.json",
                r#"{"name": "composite", "types": "./dist/src/index.d.ts"}"#,
            ),
            (
                "composite/tsconfig.json",
                r#"{"compilerOptions": {"composite": true, "outDir": "dist"}, "include": ["src"]}"#,
            ),
            ("composite/src/index.ts", ""),
        ]);
        let found = proposals(root.path(), &files);
        let by = |id: &str| {
            found
                .iter()
                .find(|proposal| proposal["id"] == format!("typescript-public-api-{id}"))
                .unwrap()
        };
        let entrypoints = |id: &str| by(id)["definition"]["inputs"]["entrypoints"].clone();
        assert_eq!(entrypoints("versions"), json!({".": "versions/lib/public.ts"}));
        assert!(
            by("partial")["needs"][0]["message"]
                .as_str()
                .unwrap()
                .contains("names partial/dist/cjs.cjs, which has no source")
        );
        assert_eq!(entrypoints("data"), json!({".": "data/src/index.ts"}));
        assert_eq!(
            by("pattern")["definition"]["inputs"],
            json!({"tsconfig": "pattern/tsconfig.build.json"})
        );
        assert_eq!(entrypoints("output"), json!({"./one": "output/src/one.ts"}));
        assert_eq!(entrypoints("composite"), json!({".": "composite/src/index.ts"}));
        assert!(
            ["versions", "data", "pattern", "output", "composite"]
                .iter()
                .all(|id| by(id)["needs"] == json!([])),
            "{found:?}"
        );
    }

    #[test]
    fn a_tsconfig_broader_than_the_entry_points_gets_them_named() {
        let (root, files) = repository(&[
            // Its tests, which explore doesn't list, may not compile with its options.
            ("tested/package.json", r#"{"name": "tested", "types": "./src/index.ts"}"#),
            (
                "tested/tsconfig.json",
                r#"{"compilerOptions": {"lib": ["es5"]}, "include": ["src", "test"]}"#,
            ),
            ("tested/src/index.ts", ""),
            // Its build scripts sit beside the sources.
            ("scripted/package.json", r#"{"name": "scripted", "types": "./src/index.ts"}"#),
            ("scripted/tsconfig.json", "{}"),
            ("scripted/src/index.ts", ""),
            ("scripted/build.ts", ""),
            // One that holds only the sources needs nothing more.
            ("exact/package.json", r#"{"name": "exact", "types": "./src/index.ts"}"#),
            ("exact/tsconfig.json", r#"{"include": ["src"]}"#),
            ("exact/src/index.ts", ""),
            ("exact/src/util.ts", ""),
        ]);
        let found = proposals(root.path(), &files);
        let inputs = |id: &str| {
            found
                .iter()
                .find(|proposal| proposal["id"] == format!("typescript-public-api-{id}"))
                .unwrap()["definition"]["inputs"]
                .clone()
        };
        assert_eq!(inputs("tested")["entrypoints"], json!({".": "tested/src/index.ts"}));
        assert_eq!(inputs("scripted")["entrypoints"], json!({".": "scripted/src/index.ts"}));
        assert_eq!(inputs("exact"), json!({"tsconfig": "exact/tsconfig.json"}));
    }

    #[test]
    fn private_packages_are_proposed_only_when_the_repository_depends_on_them() {
        let (root, files) = repository(&[
            (
                "apps/web/package.json",
                r#"{"name": "web", "private": true, "types": "./index.ts", "dependencies": {"internal": "*"}}"#,
            ),
            ("apps/web/tsconfig.json", "{}"),
            ("apps/web/index.ts", ""),
            (
                "packages/internal/package.json",
                r#"{"name": "internal", "private": true, "types": "./index.ts"}"#,
            ),
            ("packages/internal/tsconfig.json", "{}"),
            ("packages/internal/index.ts", ""),
        ]);
        let ids: Vec<Value> = proposals(root.path(), &files)
            .iter()
            .map(|proposal| proposal["id"].clone())
            .collect();
        assert_eq!(ids, [json!("typescript-public-api-internal")]);
    }

    #[test]
    fn a_tsconfig_is_chosen_by_the_sources_of_unbuilt_entry_points() {
        let (root, files) = repository(&[
            ("package.json", r#"{"name": "app", "types": "./dist/index.d.ts"}"#),
            ("tsconfig.json", r#"{"include": ["scripts"]}"#),
            ("tsconfig.build.json", r#"{"include": ["src"]}"#),
            ("scripts/release.ts", ""),
            ("src/index.ts", ""),
        ]);
        let found = proposals(root.path(), &files);
        assert_eq!(
            found[0]["definition"]["inputs"],
            json!({"tsconfig": "tsconfig.build.json", "entrypoints": {".": "src/index.ts"}})
        );
    }

    #[test]
    fn any_tsconfig_file_suggests_the_extractor() {
        let descriptor = crate::extractors::catalog()["extractors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == EXTRACTOR)
            .unwrap()
            .clone();
        let detects: Vec<&str> = descriptor["detects"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
        let matched = |file: &str| detects.iter().any(|pattern| super::super::glob(pattern).unwrap().is_match(file));
        assert!(matched("packages/a/tsconfig.build.json") && matched("tsconfig.lib.json") && matched("tsconfig.json"));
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
        // The TypeScript 6 API package alone is a compiler API too.
        std::fs::remove_dir_all(root.path().join("node_modules/typescript")).unwrap();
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
