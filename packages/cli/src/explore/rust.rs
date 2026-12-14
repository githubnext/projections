//! `rust-public-api` proposals. A root `Cargo.toml` that is a library package gets the extractor's one proposal, which
//! documents it ([`documented_at_root`]). Otherwise (a virtual workspace manifest, a binary-only root package, or crates
//! in subdirectories) `cargo rustdoc` needs a library package, so each library crate is proposed on its own with
//! `inputs.package` (and its workspace's manifest), those the most other crates depend on first. Every one is proposed,
//! up to [`PROPOSED_AT_MOST`]: a sweep tries only those its changes touch most (`super::cap`), so proposing costs
//! nothing, and a crate left out would be one no sweep could find, however often changes touch it. Past that safety
//! cap, a crate is listed as not proposed, with the reason ([`not_proposed`]). Without a library crate, nothing is
//! proposed.

use serde_json::{Value, json};
use std::path::Path;

use super::policies::{Outcome, Policy};
use super::steps::Toolchain;
use super::{candidate, slug};

mod docs_rs;

pub(super) const EXTRACTOR: &str = "rust-public-api";

/// `rust-public-api` proposed per library crate ([`candidates`]), or documented as docs.rs does; `cargo-dependencies`
/// reading the outermost workspace.
pub(super) const POLICIES: &[Policy] = &[
    Policy::template(EXTRACTOR)
        .propose(|scan, matched| Outcome::or_template(candidates(scan.root, scan.descriptor, scan.listing.files, scan.authored), matched))
        .prepare(|definition, scan, _, _| {
            document_as_docs_rs(definition, scan.id, scan.root);
            None
        })
        .toolchain(Toolchain::Rust),
    Policy::template("cargo-dependencies")
        .prepare(|definition, scan, _, _| {
            locate_workspace(definition, scan.id, scan.root, scan.listing.files);
            None
        })
        .toolchain(Toolchain::Rust),
];

/// Library crates proposed at most: a safety cap for a very large workspace, whose list would otherwise run to hundreds.
/// Far above most workspaces (ripgrep has 9 library crates), since the sweep, not this cap, bounds what is extracted.
const PROPOSED_AT_MOST: usize = 50;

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
    /// `[workspace] members` and `exclude`: paths and globs relative to its directory.
    members: Vec<String>,
    exclude: Vec<String>,
    /// The inputs that document it as docs.rs does ([`docs_rs`]).
    docs_rs: serde_json::Map<String, Value>,
}

/// A TOML string or key without its quotes, either kind.
fn unquoted(text: &str) -> String {
    text.trim().trim_matches(['"', '\'']).to_owned()
}

fn read(path: &str, text: &str, files: &[String]) -> Manifest {
    let mut manifest = Manifest {
        path: path.to_owned(),
        docs_rs: docs_rs::inputs(text),
        ..Manifest::default()
    };
    let mut section = String::new();
    // The workspace array a line continues (`members = [` over several lines).
    let mut array: Option<&str> = None;
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if let Some(name) = array {
            let (items, closed) = line.split_once(']').map_or((line, false), |(items, _)| (items, true));
            let list = if name == "members" {
                &mut manifest.members
            } else {
                &mut manifest.exclude
            };
            list.extend(items.split(',').map(unquoted).filter(|item| !item.is_empty()));
            if closed {
                array = None;
            }
            continue;
        }
        if let Some(header) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
            section = header.trim_matches(['[', ']']).trim().to_owned();
            manifest.workspace |= section == "workspace";
            manifest.library |= section == "lib";
            // `[dependencies.serde]` names one dependency.
            if let Some((table, name)) = section.rsplit_once('.')
                && table.ends_with("dependencies")
            {
                manifest.dependencies.push(unquoted(name));
            }
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = unquoted(key);
        let key = key.as_str();
        if section == "package" && key == "name" {
            manifest.package = Some(unquoted(value));
        } else if section == "workspace"
            && (key == "members" || key == "exclude")
            && let Some(items) = value.trim().strip_prefix('[')
        {
            let (items, closed) = items.split_once(']').map_or((items, false), |(items, _)| (items, true));
            let list = if key == "members" {
                &mut manifest.members
            } else {
                &mut manifest.exclude
            };
            list.extend(items.split(',').map(unquoted).filter(|item| !item.is_empty()));
            if !closed {
                array = Some(if key == "members" { "members" } else { "exclude" });
            }
        } else if section.ends_with("dependencies") && !section.starts_with("workspace") {
            // `serde = "1"`, `serde = {…}`, `serde.workspace = true`
            manifest.dependencies.push(unquoted(key.split('.').next().unwrap_or(key)));
        }
    }
    let directory = path.strip_suffix("Cargo.toml").unwrap_or_default();
    manifest.library |= files.iter().any(|file| *file == format!("{directory}src/lib.rs"));
    manifest
}

/// The proposals for `files` (paths relative to the project at `root`); `None` for another extractor, or when the root
/// `Cargo.toml` is a library package, which the extractor's own proposal documents.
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
    if documented_at_root(&manifests) {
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
            .enumerate()
            .map(|(rank, (_, manifest))| {
                let name = manifest.package.as_deref().unwrap_or_default();
                // The workspace whose members include the crate, else the crate's own manifest.
                let workspace = manifests
                    .iter()
                    .filter(|other| member(other, manifest))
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
                for (input, value) in &manifest.docs_rs {
                    definition["inputs"][input] = value.clone();
                }
                let adopted = authored
                    .iter()
                    .find(|item| item["id"] == id.as_str() || (item["extractor"] == EXTRACTOR && item["inputs"]["package"] == name))
                    .and_then(|item| item["id"].as_str());
                let project = manifest.path.strip_suffix("Cargo.toml").unwrap_or_default().trim_end_matches('/');
                let basis = json!({"pattern": "**/Cargo.toml", "count": 1, "examples": [manifest.path], "file": manifest.path, "project": project, "crates": crates.len()});
                if rank >= PROPOSED_AT_MOST && adopted.is_none() {
                    return not_proposed(&id, name, project, crates.len());
                }
                candidate(descriptor, &id, basis, adopted, definition)
            })
            .collect(),
    )
}

/// A library crate past [`PROPOSED_AT_MOST`]: not proposed, with the reason, so it is never dropped silently. It is
/// marked as one ([`super::not_proposed::MARK`]) for explore to list apart from the candidates.
fn not_proposed(id: &str, name: &str, project: &str, crates: usize) -> Value {
    json!({
        super::not_proposed::MARK: true, "projection": id, "extractor": EXTRACTOR, "project": project,
        "reason": format!(
            "{crates} library crates, more than the {PROPOSED_AT_MOST} explore proposes (those the most other crates depend on): write its definition by hand, with inputs.package {name:?}"
        ),
    })
}

/// The rule for when the extractor's own proposal, which runs `cargo rustdoc` on the root manifest without a package,
/// documents the project instead of one proposal per crate: when the root `Cargo.toml` is a package with a library.
/// `cargo rustdoc` documents only a library, so a binary-only root package (ripgrep's) fails at every revision with
/// "no library targets found"; its workspace's library crates are proposed instead.
fn documented_at_root(manifests: &[Manifest]) -> bool {
    manifests
        .iter()
        .any(|manifest| manifest.path == "Cargo.toml" && manifest.package.is_some() && manifest.library)
}

/// Sets the inputs of the `rust-public-api` `definition` (the extractor `id`) for the root package of the project at
/// `root` that document it as docs.rs does ([`docs_rs`]); a crate without `[package.metadata.docs.rs]` keeps the
/// template's.
pub(super) fn document_as_docs_rs(definition: &mut Value, id: &str, root: &Path) {
    if id != EXTRACTOR {
        return;
    }
    let Ok(text) = std::fs::read_to_string(crate::project::directory(root).join("Cargo.toml")) else {
        return;
    };
    for (input, value) in docs_rs::inputs(&text) {
        definition["inputs"][input] = value;
    }
}

/// Sets `inputs.manifestPath` of a `cargo-dependencies` `definition` (the extractor `id`) for a project in the
/// repository at `root` whose `files` hold no root `Cargo.toml` (a native extension's crate under `gems/`, say), which
/// would make every revision's metadata empty: to the outermost manifest, a workspace's first. A manifest that names its
/// package with a template placeholder is left out with its directory before this ([`super::templates`]).
pub(super) fn locate_workspace(definition: &mut Value, id: &str, root: &Path, files: &[String]) {
    if id != "cargo-dependencies" || definition["inputs"].get("manifestPath").is_some() || files.iter().any(|file| file == "Cargo.toml") {
        return;
    }
    let project = crate::project::directory(root);
    let outermost = files
        .iter()
        .filter(|file| file.rsplit('/').next() == Some("Cargo.toml"))
        .map(|file| {
            (
                file,
                std::fs::read_to_string(project.join(file)).map(|text| read(file, &text, files)),
            )
        })
        .min_by_key(|(file, manifest)| {
            let workspace = manifest.as_ref().is_ok_and(|manifest| manifest.workspace);
            (file.matches('/').count(), !workspace, (*file).clone())
        });
    if let Some((manifest, _)) = outermost {
        if !definition["inputs"].is_object() {
            definition["inputs"] = json!({});
        }
        definition["inputs"]["manifestPath"] = json!(manifest);
    }
}

/// Whether `workspace` is a workspace whose `members` include `manifest`'s crate, which its `exclude` doesn't leave out.
fn member(workspace: &Manifest, manifest: &Manifest) -> bool {
    let (Some(root), Some(directory)) = (workspace.path.strip_suffix("Cargo.toml"), manifest.path.strip_suffix("/Cargo.toml")) else {
        return false;
    };
    if !workspace.workspace {
        return false;
    }
    if workspace.path == manifest.path {
        return true;
    }
    let Some(relative) = directory.strip_prefix(root) else {
        return false;
    };
    let excluded = workspace
        .exclude
        .iter()
        .any(|path| relative == path.trim_end_matches('/') || relative.starts_with(&format!("{}/", path.trim_end_matches('/'))));
    !excluded
        && workspace
            .members
            .iter()
            .any(|pattern| super::glob(pattern.trim_end_matches('/')).is_ok_and(|glob| glob.is_match(relative)))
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
            "[workspace]\nmembers = [\n  \"crates/*\",\n  \"app\",\n]\nexclude = [\"crates/standalone\"]\n[workspace.dependencies]\nserde = \"1\"\n",
        );
        write(
            "crates/core/Cargo.toml",
            "[package]\nname = 'acme-core'\n[package.metadata.docs.rs]\nfeatures = [\"tls-rustls\"]\nrustdoc-args = [\"--cfg\", \"docsrs\"]\n",
        );
        write("crates/standalone/Cargo.toml", "[package]\nname = \"acme-standalone\"\n");
        write("crates/standalone/src/lib.rs", "");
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
            "crates/standalone/Cargo.toml",
            "crates/standalone/src/lib.rs",
            "app/Cargo.toml",
            "app/src/main.rs",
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
        let found = candidates(root.path(), &descriptor, &files, &[]).unwrap();
        let ids: Vec<&str> = found.iter().map(|candidate| candidate["id"].as_str().unwrap()).collect();
        // The binary isn't proposed; the crate two others depend on comes first.
        assert_eq!(
            ids,
            [
                "rust-public-api-acme-core",
                "rust-public-api-acme-ipc",
                "rust-public-api-acme-standalone"
            ]
        );
        // A single-quoted name loses its quotes, a member is documented through its workspace, and as docs.rs
        // documents it: with the one of its exclusive TLS features it names.
        assert_eq!(
            found[0]["definition"]["inputs"],
            json!({"toolchain": "nightly", "package": "acme-core", "features": ["tls-rustls"], "rustdocflags": ["--cfg", "docsrs"]})
        );
        // A crate without docs.rs configuration keeps the default features.
        assert_eq!(
            found[1]["definition"]["inputs"],
            json!({"toolchain": "nightly", "package": "acme-ipc"})
        );
        assert_eq!(found[0]["basis"]["file"], "crates/core/Cargo.toml");
        assert_eq!(found[0]["basis"]["project"], "crates/core");
        assert_eq!(found[0]["basis"]["crates"], 3);
        // A crate the workspace excludes is documented through its own manifest.
        assert_eq!(
            found[2]["definition"]["inputs"],
            json!({"toolchain": "nightly", "package": "acme-standalone", "manifestPath": "crates/standalone/Cargo.toml"})
        );
        // A root library package keeps the extractor's own proposal.
        write("Cargo.toml", "[package]\nname = \"acme\"\n[lib]\n[workspace]\n");
        assert!(candidates(root.path(), &descriptor, &files, &[]).is_none());
    }

    #[test]
    fn every_library_crate_is_proposed_up_to_a_safety_cap_and_the_rest_listed() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("Cargo.toml"), "[workspace]\nmembers = [\"crates/*\"]\n").unwrap();
        let write_crates = |count: usize| {
            let mut files = vec!["Cargo.toml".to_owned()];
            for number in 0..count {
                let directory = root.path().join(format!("crates/c{number:02}"));
                std::fs::create_dir_all(directory.join("src")).unwrap();
                std::fs::write(directory.join("Cargo.toml"), format!("[package]\nname = \"c{number:02}\"\n")).unwrap();
                std::fs::write(directory.join("src/lib.rs"), "").unwrap();
                files.push(format!("crates/c{number:02}/Cargo.toml"));
                files.push(format!("crates/c{number:02}/src/lib.rs"));
            }
            files
        };
        let descriptor = crate::extractors::catalog()["extractors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == EXTRACTOR)
            .unwrap()
            .clone();
        let proposed = |files: &[String]| -> (usize, Vec<Value>) {
            let found = candidates(root.path(), &descriptor, files, &[]).unwrap();
            let (left, proposed): (Vec<Value>, Vec<Value>) = found
                .into_iter()
                .partition(|candidate| candidate[super::super::not_proposed::MARK] == true);
            (proposed.len(), left)
        };
        // ripgrep's 9 library crates are all proposed: the sweep, not explore, picks which to extract.
        assert_eq!(proposed(&write_crates(9)), (9, vec![]));
        // Past the safety cap, a crate is listed with the reason, never dropped silently.
        let (count, left) = proposed(&write_crates(PROPOSED_AT_MOST + 2));
        assert_eq!(count, PROPOSED_AT_MOST);
        assert_eq!(left.len(), 2);
        assert_eq!(left[0]["projection"], "rust-public-api-c50");
        assert_eq!(left[0]["project"], "crates/c50");
        assert!(
            left[0]["reason"].as_str().unwrap().contains("inputs.package \"c50\""),
            "{}",
            left[0]
        );
    }

    #[test]
    fn only_a_root_library_package_is_documented_at_the_root() {
        let manifest = |path: &str, package: Option<&str>, library: bool| Manifest {
            path: path.to_owned(),
            package: package.map(str::to_owned),
            library,
            ..Manifest::default()
        };
        assert!(documented_at_root(&[manifest("Cargo.toml", Some("acme"), true)]));
        // A binary-only root package, a virtual workspace, or a library only in a subdirectory.
        assert!(!documented_at_root(&[manifest("Cargo.toml", Some("ripgrep"), false)]));
        assert!(!documented_at_root(&[manifest("Cargo.toml", None, false)]));
        assert!(!documented_at_root(&[manifest("crates/a/Cargo.toml", Some("a"), true)]));
    }

    #[test]
    fn a_root_package_without_a_library_proposes_its_workspace_crates_instead() {
        // As ripgrep: the root package is a binary (`[[bin]]`, no `src/lib.rs`), which `cargo rustdoc` can't document,
        // and its workspace's crates are the libraries.
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(
            "Cargo.toml",
            "[package]\nname = \"ripgrep\"\n\n[[bin]]\nname = \"rg\"\npath = \"crates/core/main.rs\"\n\n[workspace]\nmembers = [\"crates/*\"]\n\n[dependencies]\ngrep = { path = \"crates/grep\" }\n",
        );
        write("crates/core/main.rs", "");
        write(
            "crates/grep/Cargo.toml",
            "[package]\nname = \"grep\"\n[dependencies]\ngrep-searcher = { path = \"../searcher\" }\n",
        );
        write("crates/grep/src/lib.rs", "");
        write("crates/searcher/Cargo.toml", "[package]\nname = \"grep-searcher\"\n");
        write("crates/searcher/src/lib.rs", "");
        let mut files: Vec<String> = [
            "Cargo.toml",
            "crates/core/main.rs",
            "crates/grep/Cargo.toml",
            "crates/grep/src/lib.rs",
            "crates/searcher/Cargo.toml",
            "crates/searcher/src/lib.rs",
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
        let found = candidates(root.path(), &descriptor, &files, &[]).unwrap();
        let inputs: Vec<&Value> = found.iter().map(|candidate| &candidate["definition"]["inputs"]).collect();
        assert_eq!(
            inputs,
            [
                &json!({"toolchain": "nightly", "package": "grep"}),
                &json!({"toolchain": "nightly", "package": "grep-searcher"}),
            ]
        );
        // A binary alone has no library to document: nothing is proposed.
        files.retain(|file| !file.starts_with("crates/grep") && !file.starts_with("crates/searcher"));
        assert_eq!(candidates(root.path(), &descriptor, &files, &[]), Some(Vec::new()));
        // A root package with a library keeps the extractor's own proposal.
        write("src/lib.rs", "");
        files.push("src/lib.rs".to_owned());
        assert!(candidates(root.path(), &descriptor, &files, &[]).is_none());
    }

    #[test]
    fn a_root_package_is_documented_as_docs_rs_documents_it() {
        let root = tempfile::tempdir().unwrap();
        let template = json!({"id": EXTRACTOR, "extractor": EXTRACTOR, "inputs": {"toolchain": "nightly"}});
        std::fs::write(
            root.path().join("Cargo.toml"),
            "[package]\nname = \"acme\"\n\n[package.metadata.docs.rs]\nall-features = true\nrustc-args = [\"--cfg\", \"acme_unstable\"]\n",
        )
        .unwrap();
        let mut definition = template.clone();
        document_as_docs_rs(&mut definition, EXTRACTOR, root.path());
        assert_eq!(
            definition["inputs"],
            json!({"toolchain": "nightly", "allFeatures": true, "rustflags": ["--cfg", "acme_unstable"], "rustdocflags": ["--cfg", "docsrs"]})
        );
        // Without the table, or for another extractor, nothing changes.
        let mut other = template.clone();
        document_as_docs_rs(&mut other, "cargo-dependencies", root.path());
        assert_eq!(other, template);
        std::fs::write(root.path().join("Cargo.toml"), "[package]\nname = \"acme\"\n").unwrap();
        let mut definition = template.clone();
        document_as_docs_rs(&mut definition, EXTRACTOR, root.path());
        assert_eq!(definition, template);
    }

    #[test]
    fn cargo_dependencies_reads_a_nested_workspace() {
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("gems/fast/Cargo.toml", "[package]\nname = \"fast\"\n");
        write("ext/Cargo.toml", "[workspace]\nmembers = [\"a\"]\n");
        write("ext/a/Cargo.toml", "[package]\nname = \"a\"\n");
        let files: Vec<String> = ["ext/Cargo.toml", "ext/a/Cargo.toml", "gems/fast/Cargo.toml"]
            .map(str::to_owned)
            .into();
        let mut definition = json!({"id": "cargo-dependencies", "extractor": "cargo-dependencies"});
        locate_workspace(&mut definition, "cargo-dependencies", root.path(), &files);
        // The outermost manifest, a workspace before a package as deep.
        assert_eq!(definition["inputs"]["manifestPath"], "ext/Cargo.toml");
        let mut definition = json!({"id": "cargo-dependencies", "extractor": "cargo-dependencies", "inputs": {}});
        locate_workspace(&mut definition, "cargo-dependencies", root.path(), &files[1..]);
        assert_eq!(definition["inputs"]["manifestPath"], "ext/a/Cargo.toml");
        // A root manifest is the default, and other extractors are left alone.
        let files: Vec<String> = ["Cargo.toml", "ext/Cargo.toml"].map(str::to_owned).into();
        let mut definition = json!({"id": "cargo-dependencies", "extractor": "cargo-dependencies"});
        locate_workspace(&mut definition, "cargo-dependencies", root.path(), &files);
        locate_workspace(&mut definition, "rust-public-api", root.path(), &files[1..]);
        assert!(definition.get("inputs").is_none());
    }
}
