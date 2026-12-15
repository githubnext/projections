//! Resolved Cargo metadata.

use anyhow::{Context as _, Result, ensure};
use projections_extractor_sdk::redaction::without_credentials;
use projections_extractor_sdk::{
    Context, Descriptor, Trust, array, canonical, execute, extraction, input, key, object, parse_json, path, percent, read_json,
    relationship, stable, strings, text, unique_relationships,
};
use serde_json::{Value, json};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub const ID: &str = "cargo-dependencies";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Cargo dependencies",
        description: "Resolved Cargo metadata",
        schema: "graph/v0",
        renderer: "dependencies",
        trust: Trust::WhenExecutingTools,
        access: projections_extractor_sdk::Access::Checkout,
        determinism: projections_extractor_sdk::Determinism::Environmental,
        inputs: json!({"metadataPath":"Pre-exported cargo metadata JSON; otherwise runs Cargo","manifestPath":"Cargo.toml path; default Cargo.toml","cargoPath":"Cargo executable"}),
        template_inputs: None,
        template_execution: Some(json!({"environment": ["HOME", "USERPROFILE", "RUSTUP_HOME", "CARGO_HOME"]})),
        detects: &["Cargo.toml", "**/Cargo.toml"],
    }
}

pub fn requires_trust(inputs: &Value) -> bool {
    inputs.get("metadataPath").is_none()
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let manifest = parent(&path(inputs, "manifestPath").unwrap_or_else(|| "Cargo.toml".to_owned()));
    named_or(inputs, &["metadataPath"], under(&manifest, &["**/Cargo.toml", "Cargo.lock"]))
}

/// The programs this extractor runs with `inputs`, which `projections doctor` and `explore` check are installed.
pub fn programs(inputs: &Value) -> Vec<projections_extractor_sdk::Program> {
    if inputs.get("metadataPath").is_some() {
        return Vec::new();
    }
    vec![projections_extractor_sdk::Program::named(
        inputs,
        "cargoPath",
        "cargo",
        "install Rust with rustup (https://rustup.rs)",
    )]
}

pub fn collect(cx: &Context) -> Result<Value> {
    let (root, definition) = (cx.root(), cx.definition());
    cargo(root, definition, cx)
}

fn cargo(root: &Path, d: &Value, cx: &Context) -> Result<Value> {
    let declared = match d["inputs"].get("metadataPath") {
        Some(_) => input(d, "metadataPath", None)?,
        None => input(d, "manifestPath", Some("Cargo.toml"))?,
    };
    // A revision without the declared metadata or manifest (before it was added) has no packages.
    if !cx.subject_exists(declared)? {
        return Ok(extraction(
            "graph/v0",
            vec![],
            vec![],
            Some(json!({"source":"cargo metadata","effective":true})),
        ));
    }
    let mut limitations = vec![json!(
        "Cargo resolve includes target-specific dependency conditions; it is not a single-target build graph."
    )];
    let model = if d["inputs"].get("metadataPath").is_some() {
        read_json(root, declared)?
    } else {
        let manifest = path(root, declared, false, false)?;
        let cargo = Cargo {
            cx,
            root,
            program: input(d, "cargoPath", Some("cargo"))?,
        };
        let (model, limitation) = resolve(&cargo, &manifest)?;
        limitations.extend(limitation.map(Value::from));
        model
    };
    ensure!(model["version"] == 1, "Unsupported Cargo metadata version; expected version 1");
    let workspace = text(&model["workspace_root"], "workspace_root")?;
    let mut packages = vec![];
    for p in array(&model["packages"], "Cargo packages")? {
        // A Git source's URL can carry a token (`git+https://token@…`), which never belongs in an ID or the data.
        let source = if p["source"].is_null() {
            Cow::Borrowed("local")
        } else {
            without_credentials(text(&p["source"], "package.source")?)
        };
        let place = if source == "local" {
            let manifest = text(&p["manifest_path"], "package.manifest_path")?;
            workspace_relative(workspace, Path::new(manifest).parent().unwrap_or(Path::new("")))
        } else {
            String::new()
        };
        packages.push(Package {
            id: text(&p["id"], "package.id")?,
            name: text(&p["name"], "package.name")?,
            version: text(&p["version"], "package.version")?,
            source,
            place,
        });
    }
    // Two copies whose sources differ only in their credentials are one package once those are dropped: both of
    // Cargo's IDs name its node.
    let mut unique: Vec<Package> = vec![];
    let mut aliases = vec![];
    for package in packages {
        let raw = package.id;
        let at = match unique.iter().position(|kept| kept.same(&package)) {
            Some(at) => at,
            None => {
                unique.push(package);
                unique.len() - 1
            }
        };
        aliases.push((raw, at));
    }
    let identities = package_identities(&unique)?;
    let mut ids = BTreeMap::new();
    for (raw, at) in aliases {
        ensure!(
            ids.insert(raw.to_owned(), identities[at].clone()).is_none(),
            "Duplicate Cargo package ID"
        );
    }
    let mut nodes = vec![];
    for (Package { name, version, source, .. }, id) in unique.iter().zip(identities) {
        nodes.push(json!({"id":id,"kind":"package","label":name,"data":{"name":name,"version":version,"source":source},"confidence":"authoritative"}));
    }
    object(&model["resolve"], "Cargo resolve (a resolved metadata graph is required)")?;
    let mut edges = vec![];
    for n in array(&model["resolve"]["nodes"], "Cargo resolve.nodes")? {
        let from = ids
            .get(text(&n["id"], "resolve node.id")?)
            .context("Cargo resolve references an unknown package")?;
        for dep in array(&n["deps"], "Cargo resolve node.deps")? {
            let to = ids
                .get(text(&dep["pkg"], "dependency.pkg")?)
                .context("Cargo dependency references an unknown package")?;
            let mut kinds = vec![];
            for raw in array(&dep["dep_kinds"], "dependency.dep_kinds")? {
                object(raw, "dependency kind")?;
                let kind = if raw["kind"].is_null() {
                    "normal"
                } else {
                    text(&raw["kind"], "dependency kind")?
                };
                let target = if raw["target"].is_null() {
                    Value::Null
                } else {
                    json!(text(&raw["target"], "dependency target")?)
                };
                kinds.push(json!({"kind":kind,"target":target}));
            }
            kinds.sort_by_key(stable);
            let name = text(&dep["name"], "dependency.name")?;
            let mut e = relationship("depends-on", from, to);
            e["id"] = json!(key(&["depends-on", from, to, name]));
            e["data"] = json!({"name":name,"kinds":kinds});
            edges.push(e);
        }
    }
    let mut members = BTreeSet::new();
    for id in strings(&model["workspace_members"], "workspace_members")? {
        members.insert(ids.get(&id).context("Cargo workspace references an unknown package")?.clone());
    }
    for node in &mut nodes {
        node["data"]["workspaceMember"] = json!(members.contains(node["id"].as_str().unwrap()));
    }
    Ok(extraction(
        "graph/v0",
        nodes,
        unique_relationships(edges),
        Some(json!({"source":"cargo metadata","effective":true,"limitations":limitations})),
    ))
}

/// The Cargo executable, run in `root` without installing a toolchain.
struct Cargo<'a> {
    cx: &'a Context,
    root: &'a Path,
    program: &'a str,
}

impl Cargo<'_> {
    fn run(&self, arguments: &[&str]) -> Result<String> {
        let argv = std::iter::once(self.program)
            .chain(arguments.iter().copied())
            .map(str::to_owned)
            .collect();
        // Never a toolchain install mid-extraction (a pinned `rust-toolchain.toml`'s, say): concurrent extractions
        // would each start one into whatever rustup home they find, and race.
        let environment = BTreeMap::from([("RUSTUP_AUTO_INSTALL".to_owned(), "0".to_owned())]);
        execute(self.cx, self.root, argv, None, environment, true).map_err(|error| {
            if format!("{error:#}").contains("is not installed") {
                error.context(
                    "cargo-dependencies uses an installed rustup toolchain and never installs one: install the toolchain the project pins with `rustup toolchain install`, and grant `RUSTUP_HOME` and `CARGO_HOME` in `execution.environment` when rustup isn't in your home directory",
                )
            } else {
                error
            }
        })
    }

    fn json(&self, arguments: &[&str]) -> Result<Value> {
        parse_json(&self.run(arguments)?).context("Extractor tool did not produce valid JSON")
    }
}

/// The Cargo release that reads `resolver.lockfile-path`, stable since 1.97.
const LOCKFILE_PATH_SINCE: (u64, u64) = (1, 97);

/// `cargo --version`'s `(major, minor)`: `cargo 1.97.1 (c980f4866 2026-06-30)`.
fn cargo_release(version: &str) -> Option<(u64, u64)> {
    let mut parts = version.split_whitespace().nth(1)?.split(['.', '-']);
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

/// Cargo's resolved metadata for `manifest`, a function of the revision: Cargo
/// reads the workspace's `Cargo.lock` only when the revision holds it, never one
/// Git ignores (a developer's, in place, or one an earlier extraction left in a
/// reused workspace). From Cargo 1.97 it resolves against a scratch copy, so the
/// checkout is never written either. Returns a limitation when the result also
/// depends on the registry at extraction time.
fn resolve(cargo: &Cargo, manifest: &Path) -> Result<(Value, Option<String>)> {
    let manifest_arg = manifest.to_string_lossy().into_owned();
    let release = cargo_release(&cargo.run(&["--version"])?);
    let located = cargo.json(&[
        "locate-project",
        "--workspace",
        "--message-format",
        "json",
        "--manifest-path",
        &manifest_arg,
    ])?;
    let workspace = Path::new(text(&located["root"], "locate-project root")?)
        .parent()
        .context("Cargo located a workspace manifest without a directory")?;
    let on_disk = workspace.join("Cargo.lock");
    let tracked = revision_lockfile(cargo.cx, workspace)?;
    let mut metadata = vec!["metadata", "--format-version", "1", "--manifest-path", &manifest_arg];
    let unlocked = "This revision has no Cargo.lock, so Cargo chose each version from the registry as it was at extraction time.";
    let stale = |path: &str, updated: &str| {
        format!(
            "{path} doesn't match its manifests at this revision, so Cargo updated {updated}, choosing the versions it had to from the registry as it was at extraction time."
        )
    };
    if release.is_some_and(|release| release >= LOCKFILE_PATH_SINCE) {
        let scratch = tempfile::Builder::new().prefix("projections-cargo-lock-").tempdir()?;
        let lockfile = scratch.path().join("Cargo.lock");
        let seed = match &tracked {
            Some(_) => Some(fs::read(&on_disk).with_context(|| format!("Cannot read {}", on_disk.display()))?),
            None => None,
        };
        if let Some(seed) = &seed {
            fs::write(&lockfile, seed)?;
        }
        let setting = format!(
            "resolver.lockfile-path={}",
            serde_json::to_string(lockfile.to_str().context("Non-UTF-8 temporary directory")?)?
        );
        metadata.extend(["--config", &setting]);
        let model = cargo.json(&metadata)?;
        let limitation = match (&tracked, seed) {
            (None, _) => Some(unlocked.to_owned()),
            (Some(path), Some(seed)) if fs::read(&lockfile).ok().as_ref() != Some(&seed) => Some(stale(path.as_str(), "a copy")),
            _ => None,
        };
        return Ok((model, limitation));
    }
    // An older Cargo reads and writes the workspace's own lockfile.
    if let Some(path) = &tracked {
        let before = fs::read(&on_disk).ok();
        let model = cargo.json(&metadata)?;
        let limitation = (fs::read(&on_disk).ok() != before).then(|| stale(path.as_str(), "it"));
        return Ok((model, limitation));
    }
    let leftover = on_disk.exists();
    if leftover && cargo.cx.mode() != "in-place" {
        // A lockfile Git ignores in a copy Projections owns is left from an earlier extraction.
        fs::remove_file(&on_disk).with_context(|| format!("Cannot remove {}", on_disk.display()))?;
    }
    let model = cargo.json(&metadata);
    if !leftover || cargo.cx.mode() != "in-place" {
        // Cargo wrote it; no later extraction should read it.
        let _ = fs::remove_file(&on_disk);
    }
    let limitation = if leftover && cargo.cx.mode() == "in-place" {
        "Approximate: this revision has no Cargo.lock, but Cargo older than 1.97 read the one Git ignores in the working tree, so versions follow it rather than the revision; Cargo 1.97 or later resolves without it."
    } else {
        unlocked
    };
    Ok((model?, Some(limitation.to_owned())))
}

/// The repository-relative path of `workspace`'s `Cargo.lock` when the examined
/// revision holds it: a file Git lists there (not one it ignores) in the scope.
fn revision_lockfile(cx: &Context, workspace: &Path) -> Result<Option<String>> {
    let Some(repository) = cx.repository_root() else {
        return Ok(None);
    };
    let workspace = canonical(workspace).with_context(|| format!("Cannot resolve {}", workspace.display()))?;
    let Ok(relative) = workspace.strip_prefix(repository) else {
        return Ok(None);
    };
    let mut parts: Vec<String> = relative
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    parts.push("Cargo.lock".into());
    let lockfile = parts.join("/");
    Ok(cx.repository_files()?.binary_search(&lockfile).is_ok().then_some(lockfile))
}

/// Where a package comes from, without what selects its version: a Git source's
/// requested revision (`?rev=`, `?branch=`, `?tag=`) and resolved commit (`#...`).
fn source_identity(source: &str) -> &str {
    let end = source.find(['?', '#']).unwrap_or(source.len());
    &source[..end]
}

/// The semver-compatible line Cargo unifies versions within: `2`, `0.4` or `0.0.3`.
fn compatible_line(version: &str) -> String {
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let parts: Vec<&str> = core.split('.').collect();
    match parts.as_slice() {
        ["0", "0", patch, ..] => format!("0.0.{patch}"),
        ["0", minor, ..] => format!("0.{minor}"),
        [major, ..] => (*major).to_owned(),
        [] => version.to_owned(),
    }
}

/// One resolved package. `place` is a local package's workspace-relative directory.
struct Package<'a> {
    id: &'a str,
    name: &'a str,
    version: &'a str,
    source: Cow<'a, str>,
    place: String,
}

impl Package<'_> {
    /// Whether `other` is the same package: its name, version, source and place, whatever Cargo's ID says.
    fn same(&self, other: &Package) -> bool {
        self.name == other.name && self.version == other.version && self.source == other.source && self.place == other.place
    }
}

/// `directory` relative to `workspace`, with `/` separators; `..` segments when it
/// lies outside, as a path dependency may.
fn workspace_relative(workspace: &str, directory: &Path) -> String {
    let workspace: Vec<_> = Path::new(workspace).components().collect();
    let directory: Vec<_> = directory.components().collect();
    let common = workspace.iter().zip(&directory).take_while(|(a, b)| a == b).count();
    let mut parts = vec!["..".to_owned(); workspace.len() - common];
    parts.extend(
        directory[common..]
            .iter()
            .map(|part| part.as_os_str().to_string_lossy().into_owned()),
    );
    if parts.is_empty() { ".".into() } else { parts.join("/") }
}

/// Stable package IDs, a function of each package alone: its name, its source
/// without a Git revision, and the semver-compatible line Cargo unifies versions
/// within (`@1`, `@0.4`), so a compatible update is one modified package and the
/// ID never depends on which other versions the graph holds. A new major line is
/// another package, as it is to Cargo. Two resolved versions of one line (from
/// two Git revisions) are told apart by their full version. Local packages are
/// identified by name, and by their directory when several share it.
fn package_identities(packages: &[Package]) -> Result<Vec<String>> {
    let base = |p: &Package| key(&["cargo", p.name, source_identity(&p.source)]);
    let line = |p: &Package| format!("{}@{}", base(p), percent(&compatible_line(p.version)));
    let mut groups: BTreeMap<String, usize> = BTreeMap::new();
    for package in packages {
        let group = if package.source == "local" { base(package) } else { line(package) };
        *groups.entry(group).or_default() += 1;
    }
    let mut seen = BTreeSet::new();
    let mut result = vec![];
    for package @ Package { name, version, source, .. } in packages {
        let id = if source == "local" {
            let id = base(package);
            // Local packages that share a name are told apart by where they live,
            // which, unlike their versions, is how the workspace distinguishes them.
            if groups[&id] > 1 {
                format!("{id}@{}", percent(&package.place))
            } else {
                id
            }
        } else {
            let id = line(package);
            if groups[&id] > 1 {
                format!("{}@{}", base(package), percent(version))
            } else {
                id
            }
        };
        ensure!(
            seen.insert(id.clone()),
            "Cargo resolved {name} {version} more than once from {source}"
        );
        result.push(id);
    }
    Ok(result)
}

#[cfg(test)]
mod tests;
