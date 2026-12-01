//! `typescript-public-api` proposals: one per package that declares its public API (`exports`, `types` or `typings`)
//! beside a `tsconfig.json`, with that tsconfig as its input, so the extractor finds the package and its entrypoints
//! from the `exports` it already reads. A repository with no such package gets the extractor's one proposal, marked as
//! needing configuration. Each says when the repository's own TypeScript, which the extractor uses, isn't installed.

use serde_json::{Value, json};
use std::path::Path;

use super::{EXAMPLES, candidate, slug};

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
    let mut seen = std::collections::BTreeSet::new();
    let mut found: Vec<Value> = files
        .iter()
        .filter(|file| file.rsplit('/').next() == Some("package.json"))
        .filter_map(|manifest| {
            let directory = manifest.strip_suffix("package.json").unwrap_or_default().trim_end_matches('/');
            let tsconfig = if directory.is_empty() {
                "tsconfig.json".to_owned()
            } else {
                format!("{directory}/tsconfig.json")
            };
            if !files.contains(&tsconfig) {
                return None;
            }
            let value: Value = serde_json::from_slice(&std::fs::read(project.join(manifest)).ok()?).ok()?;
            if ["exports", "types", "typings"].iter().all(|field| value.get(*field).is_none()) {
                return None;
            }
            let name = value["name"]
                .as_str()
                .unwrap_or(if directory.is_empty() { "root" } else { directory });
            let id = unique(&mut seen, slug(name.rsplit('/').next().unwrap_or(name)), &slug(directory));
            let mut definition = descriptor["template"].clone();
            definition["id"] = json!(id);
            definition["title"] = json!(format!("{}: {name}", descriptor["title"].as_str().unwrap_or(EXTRACTOR)));
            definition["inputs"] = json!({"tsconfig": tsconfig});
            let adopted = authored
                .iter()
                .find(|item| {
                    item["id"] == id.as_str() || (item["extractor"] == EXTRACTOR && item["inputs"]["tsconfig"] == tsconfig.as_str())
                })
                .and_then(|item| item["id"].as_str());
            let basis = json!({"pattern": "**/package.json", "count": 1, "examples": [manifest], "file": manifest});
            let mut proposal = candidate(descriptor, &id, basis, adopted, definition);
            proposal["needs"] = json!(installed(&project, directory).into_iter().collect::<Vec<_>>());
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

/// Why the extractor can't run yet in `directory` (project-relative): the repository's own `typescript` isn't installed
/// there or above it, as Node resolves it.
fn installed(project: &Path, directory: &str) -> Option<Value> {
    let start = project.join(directory);
    let found = start
        .ancestors()
        .take_while(|ancestor| ancestor.starts_with(project))
        .any(|ancestor| ancestor.join("node_modules").join("typescript").join("package.json").is_file());
    (!found).then(|| {
        json!({"kind": "install", "message":
            "the repository's own TypeScript isn't installed (npm ci, pnpm install)"})
    })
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
            r#"{"name": "@acme/sdk", "exports": {".": "./dist/index.js"}}"#,
        );
        write("packages/sdk/tsconfig.json", "{}");
        write("packages/app/package.json", r#"{"name": "app"}"#);
        write("packages/app/tsconfig.json", "{}");
        write("node_modules/typescript/package.json", "{}");
        let files: Vec<String> = [
            "package.json",
            "tsconfig.json",
            "packages/sdk/package.json",
            "packages/sdk/tsconfig.json",
            "packages/app/package.json",
            "packages/app/tsconfig.json",
        ]
        .map(str::to_owned)
        .into();
        let descriptor = crate::collectors::catalog()["extractors"]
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
        let bare: Vec<String> = files.iter().filter(|file| !file.contains("sdk")).cloned().collect();
        let found = candidates(root.path(), &descriptor, &bare, &[], "**/tsconfig.json", 2);
        assert_eq!(found[0]["id"], EXTRACTOR);
        let kinds: Vec<&Value> = found[0]["needs"].as_array().unwrap().iter().map(|need| &need["kind"]).collect();
        assert_eq!(kinds, [&json!("configuration"), &json!("install")]);
    }
}
