//! `rust-public-api` proposals. A root `Cargo.toml` that is a package gets the extractor's one proposal, which documents
//! it. Otherwise (a virtual workspace manifest, or crates in subdirectories) `cargo rustdoc` needs a package, so each
//! library crate is proposed on its own with `inputs.package` (and its workspace's manifest), those the most other
//! crates depend on first, at most [`MOST`] of them: each runs `cargo rustdoc` on every revision a sweep tries.

use serde_json::{Value, json};
use std::path::Path;

use super::{candidate, slug};

pub(super) const EXTRACTOR: &str = "rust-public-api";

/// Library crates proposed at most.
const MOST: usize = 8;

/// What a `Cargo.toml` declares, read line by line: enough to propose, not to build.
#[derive(Debug, Default)]
struct Manifest {
    path: String,
    /// `[package] name`.
    package: Option<String>,
    workspace: bool,
    library: bool,
    /// Keys of its dependency tables (`[dependencies]`, `[dev-dependencies]`, `[target.….dependencies]`).
    dependencies: Vec<String>,
}

fn read(path: &str, text: &str, files: &[String]) -> Manifest {
    let mut manifest = Manifest {
        path: path.to_owned(),
        ..Manifest::default()
    };
    let mut section = String::new();
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if let Some(header) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
            section = header.trim_matches(['[', ']']).trim().to_owned();
            manifest.workspace |= section == "workspace";
            manifest.library |= section == "lib";
            // `[dependencies.serde]` names one dependency.
            if let Some((table, name)) = section.rsplit_once('.')
                && table.ends_with("dependencies")
            {
                manifest.dependencies.push(name.trim_matches('"').to_owned());
            }
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().trim_matches('"');
        if section == "package" && key == "name" {
            manifest.package = Some(value.trim().trim_matches('"').to_owned());
        } else if section.ends_with("dependencies") && !section.starts_with("workspace") {
            // `serde = "1"`, `serde = {…}`, `serde.workspace = true`
            manifest
                .dependencies
                .push(key.split('.').next().unwrap_or(key).trim_matches('"').to_owned());
        }
    }
    let directory = path.strip_suffix("Cargo.toml").unwrap_or_default();
    manifest.library |= files.iter().any(|file| *file == format!("{directory}src/lib.rs"));
    manifest
}

/// The proposals for `files` (paths relative to the project at `root`); `None` for another extractor, or when the root
/// `Cargo.toml` is a package, which the extractor's own proposal documents.
pub(super) fn candidates(root: &Path, descriptor: &Value, files: &[String], authored: &[&Value]) -> Option<Vec<Value>> {
    if descriptor["id"] != EXTRACTOR {
        return None;
    }
    let project = crate::project::directory(root);
    let manifests: Vec<Manifest> = files
        .iter()
        .filter(|file| file.rsplit('/').next() == Some("Cargo.toml"))
        .filter_map(|file| Some(read(file, &std::fs::read_to_string(project.join(file)).ok()?, files)))
        .collect();
    if manifests
        .iter()
        .any(|manifest| manifest.path == "Cargo.toml" && manifest.package.is_some())
    {
        return None;
    }
    let crates: Vec<&Manifest> = manifests
        .iter()
        .filter(|manifest| manifest.library && manifest.package.is_some())
        .collect();
    let dependents = |name: &str| {
        manifests
            .iter()
            .filter(|manifest| manifest.package.as_deref() != Some(name) && manifest.dependencies.iter().any(|key| key == name))
            .count()
    };
    let mut ranked: Vec<(usize, &Manifest)> = crates
        .iter()
        .map(|manifest| (dependents(manifest.package.as_deref().unwrap_or_default()), *manifest))
        .collect();
    ranked.sort_by(|(a, left), (b, right)| b.cmp(a).then_with(|| left.path.cmp(&right.path)));
    let mut seen = std::collections::BTreeSet::new();
    Some(
        ranked
            .into_iter()
            .take(MOST)
            .map(|(_, manifest)| {
                let name = manifest.package.as_deref().unwrap_or_default();
                // The nearest workspace manifest at or above the crate, else the crate's own.
                let workspace = manifests
                    .iter()
                    .filter(|other| other.workspace)
                    .filter(|other| manifest.path.starts_with(other.path.strip_suffix("Cargo.toml").unwrap_or_default()))
                    .max_by_key(|other| other.path.len())
                    .map_or(manifest.path.as_str(), |other| other.path.as_str());
                let id = [slug(name)]
                    .into_iter()
                    .chain((2..).map(|number| format!("{}-{number}", slug(name))))
                    .map(|suffix| format!("{EXTRACTOR}-{suffix}"))
                    .find(|id| seen.insert(id.clone()))
                    .unwrap_or_default();
                let mut definition = descriptor["template"].clone();
                definition["id"] = json!(id);
                definition["title"] = json!(format!("{}: {name}", descriptor["title"].as_str().unwrap_or(EXTRACTOR)));
                definition["inputs"]["package"] = json!(name);
                if workspace != "Cargo.toml" {
                    definition["inputs"]["manifestPath"] = json!(workspace);
                }
                let adopted = authored
                    .iter()
                    .find(|item| item["id"] == id.as_str() || (item["extractor"] == EXTRACTOR && item["inputs"]["package"] == name))
                    .and_then(|item| item["id"].as_str());
                let basis = json!({"pattern": "**/Cargo.toml", "count": 1, "examples": [manifest.path], "file": manifest.path, "crates": crates.len()});
                candidate(descriptor, &id, basis, adopted, definition)
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_virtual_workspace_proposes_its_library_crates_most_depended_on_first() {
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(
            "Cargo.toml",
            "[workspace]\nmembers = [\"crates/*\", \"app\"]\n[workspace.dependencies]\nserde = \"1\"\n",
        );
        write("crates/core/Cargo.toml", "[package]\nname = \"acme-core\"\n");
        write("crates/core/src/lib.rs", "");
        write(
            "crates/ipc/Cargo.toml",
            "[package]\nname = \"acme-ipc\"\n[lib]\npath = \"lib.rs\"\n[dependencies]\nacme-core.workspace = true\n",
        );
        write(
            "app/Cargo.toml",
            "[package]\nname = \"acme-app\" # the binary\n[dependencies]\nacme-core = { path = \"../crates/core\" }\n[dependencies.acme-ipc]\npath = \"../crates/ipc\"\n",
        );
        write("app/src/main.rs", "");
        let files: Vec<String> = [
            "Cargo.toml",
            "crates/core/Cargo.toml",
            "crates/core/src/lib.rs",
            "crates/ipc/Cargo.toml",
            "app/Cargo.toml",
            "app/src/main.rs",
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
        let found = candidates(root.path(), &descriptor, &files, &[]).unwrap();
        let ids: Vec<&str> = found.iter().map(|candidate| candidate["id"].as_str().unwrap()).collect();
        // The binary isn't proposed; the crate two others depend on comes first.
        assert_eq!(ids, ["rust-public-api-acme-core", "rust-public-api-acme-ipc"]);
        assert_eq!(
            found[0]["definition"]["inputs"],
            json!({"toolchain": "nightly", "package": "acme-core"})
        );
        assert_eq!(found[0]["basis"]["file"], "crates/core/Cargo.toml");
        assert_eq!(found[0]["basis"]["crates"], 2);
        // A root package keeps the extractor's own proposal.
        write("Cargo.toml", "[package]\nname = \"acme\"\n[workspace]\n");
        assert!(candidates(root.path(), &descriptor, &files, &[]).is_none());
    }
}
