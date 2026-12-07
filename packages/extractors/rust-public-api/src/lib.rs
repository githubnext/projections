//! Rust public API, from rustdoc's JSON output.
//!
//! Runs the project's own `cargo rustdoc` with a nightly toolchain (rustdoc
//! JSON is unstable) and converts the documented public items into `api/v0`
//! declarations with the contract facts the Cargo SemVer reference's rules
//! inspect. A glob re-export of another crate (`pub use other::*`), and a named
//! one of another crate in the workspace (`pub use sibling::Item`), is expanded
//! from that crate's own rustdoc JSON, as rustdoc's HTML shows it. A
//! pre-generated rustdoc JSON file can be imported instead.

mod cargo;
mod model;

pub use model::{Dependency, FORMAT_VERSIONS, api};

use cargo::{Cargo, dependencies, read_rustdoc};

use anyhow::{Context as _, Result, bail, ensure};
use projections_extractor_sdk::{Context, Descriptor, Scratch, Trust, input, parse_json, path, read_json, slashed, strings};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

pub const ID: &str = "rust-public-api";

/// The largest rustdoc JSON document read, which includes paths into std.
pub(crate) const MAX_RUSTDOC_BYTES: usize = 32 * 1024 * 1024;

const MISSING: &str = "`rust-public-api` uses an installed rustup toolchain and never installs one: install `inputs.toolchain` \
    with `rustup toolchain install`, and grant `RUSTUP_HOME` and `CARGO_HOME` in `execution.environment` when rustup isn't in your home directory";
const NIGHTLY: &str = "`rust-public-api` reads rustdoc's JSON output, which requires a nightly toolchain: \
    set `inputs.toolchain` to an installed nightly (for example `nightly-2026-09-17`), or import a generated file with `inputs.rustdocJson`";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Rust public API",
        description: "rustdoc JSON public items",
        schema: "api/v0",
        renderer: "api",
        trust: Trust::WhenExecutingTools,
        access: projections_extractor_sdk::Access::Checkout,
        determinism: projections_extractor_sdk::Determinism::Environmental,
        inputs: json!({
            "manifestPath": "Cargo.toml path; default Cargo.toml",
            "package": "Package to document in a workspace",
            "toolchain": "rustup toolchain with rustdoc JSON, such as a pinned nightly",
            "features": "Features to enable",
            "allFeatures": "Enable every feature",
            "noDefaultFeatures": "Disable default features",
            "rustflags": "rustc flags for every crate built, such as a --cfg",
            "rustdocflags": "rustdoc flags, such as a --cfg",
            "cargoPath": "Cargo executable",
            "rustdocJson": "Pre-generated rustdoc JSON file; otherwise runs cargo rustdoc"
        }),
        template_inputs: Some(json!({"toolchain": "nightly"})),
        template_execution: Some(json!({"environment": ["HOME", "USERPROFILE", "RUSTUP_HOME", "CARGO_HOME"]})),
        detects: &["Cargo.toml", "**/Cargo.toml"],
    }
}

pub fn requires_trust(inputs: &Value) -> bool {
    inputs.get("rustdocJson").is_none()
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let rustdoc = named(inputs, &["rustdocJson"]);
    if !rustdoc.is_empty() {
        return rustdoc;
    }
    under(
        &parent(&path(inputs, "manifestPath").unwrap_or_else(|| "Cargo.toml".to_owned())),
        &["**/*.rs", "**/Cargo.toml"],
    )
}

/// The programs this extractor runs with `inputs`, which `projections doctor` and `explore` check are installed.
pub fn programs(inputs: &Value) -> Vec<projections_extractor_sdk::Program> {
    if inputs.get("rustdocJson").is_some() {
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
    let declared = match definition["inputs"].get("rustdocJson") {
        Some(_) => input(definition, "rustdocJson", None)?,
        None => input(definition, "manifestPath", Some("Cargo.toml"))?,
    };
    // A revision without the declared rustdoc JSON or manifest (before it was added) has no API.
    if !cx.subject_exists(declared)? {
        return Ok(projections_extractor_sdk::extraction(
            "api/v0",
            vec![],
            vec![],
            Some(serde_json::json!({"ecosystem": "rust"})),
        ));
    }
    // Nor does one without the requested package: a crate a change adds or removes.
    if definition["inputs"].get("rustdocJson").is_none()
        && definition["inputs"].get("package").is_some()
        && !declares_package(cx, input(definition, "package", None)?)?
    {
        cx.missing_input(input(definition, "package", None)?);
        let mut absent = projections_extractor_sdk::extraction("api/v0", vec![], vec![], Some(serde_json::json!({"ecosystem": "rust"})));
        absent["presence"] = "absent".into();
        return Ok(absent);
    }
    let documentation = if definition["inputs"].get("rustdocJson").is_some() {
        Documentation {
            document: read_json(root, declared)?,
            dependencies: Vec::new(),
            limitations: BTreeSet::new(),
            base: ".".to_owned(),
        }
    } else {
        rustdoc(root, definition, cx)?
    };
    let mut extraction = api(&documentation.document, &documentation.dependencies, &documentation.base)?;
    if !documentation.limitations.is_empty() {
        let mut limitations = documentation.limitations;
        for limitation in extraction["metadata"]["limitations"].as_array().into_iter().flatten() {
            limitations.extend(limitation.as_str().map(str::to_owned));
        }
        extraction["metadata"]["limitations"] = json!(limitations);
    }
    Ok(extraction)
}

/// A crate's rustdoc JSON, the JSON of the crates its re-exports read from
/// that are expanded, what couldn't be documented, and the directory (relative to the root)
/// rustdoc's span paths are relative to.
struct Documentation {
    document: Value,
    dependencies: Vec<model::Dependency>,
    limitations: BTreeSet<String>,
    base: String,
}

/// Whether a `Cargo.toml` in the revision names package `name` in its `[package]` table.
fn declares_package(cx: &Context, name: &str) -> Result<bool> {
    for file in cx.files()?.iter().filter(|file| file.rsplit('/').next() == Some("Cargo.toml")) {
        if package_name(&cx.read_source(file)?).as_deref() == Some(name) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The `[package] name` a manifest declares, read line by line.
fn package_name(manifest: &str) -> Option<String> {
    let mut section = "";
    for line in manifest.lines().map(|line| line.split('#').next().unwrap_or_default().trim()) {
        if line.starts_with('[') {
            section = line;
        } else if section == "[package]"
            && let Some((key, value)) = line.split_once('=')
            && key.trim() == "name"
        {
            return Some(value.trim().trim_matches(['"', '\'']).to_owned());
        }
    }
    None
}

/// Runs `cargo rustdoc` for the package's library and reads its JSON output,
/// then that of each crate its glob re-exports, or named re-exports of a
/// workspace crate, read from. The base is the
/// workspace root's directory relative to the root: Cargo runs rustdoc there,
/// so its span paths are relative to it, even when `manifestPath` is a
/// member's manifest.
fn rustdoc(root: &Path, d: &Value, cx: &Context) -> Result<Documentation> {
    cx.require_trust()?;
    let manifest_input = input(d, "manifestPath", Some("Cargo.toml"))?;
    let manifest = path(root, manifest_input, false, false)?;
    let scratch = Scratch::temporary("rustdoc")?;
    let package = match d["inputs"].get("package") {
        Some(_) => Some(input(d, "package", None)?.to_owned()),
        None => None,
    };
    let features = match d["inputs"].get("features") {
        Some(features) => strings(features, "inputs.features")?,
        None => Vec::new(),
    };
    let mut switches = Vec::new();
    for (name, flag) in [("allFeatures", "--all-features"), ("noDefaultFeatures", "--no-default-features")] {
        if let Some(value) = d["inputs"].get(name) {
            ensure!(value.is_boolean(), "`inputs.{name}` must be a boolean");
            if value == true {
                switches.push(flag.to_owned());
            }
        }
    }
    // rustup never installs a toolchain mid-extraction: concurrent extractions would each download it into
    // whatever rustup home they find, and could leave it half installed.
    let mut overrides = BTreeMap::from([("RUSTUP_AUTO_INSTALL".to_owned(), "0".to_owned())]);
    if d["inputs"].get("toolchain").is_some() {
        let toolchain = input(d, "toolchain", None)?;
        ensure!(
            !toolchain.starts_with('-') && !toolchain.contains(['/', '\\']),
            "`inputs.toolchain` must name a rustup toolchain"
        );
        overrides.insert("RUSTUP_TOOLCHAIN".to_owned(), toolchain.to_owned());
    }
    // Each list in Cargo's encoded form, which keeps a flag with spaces whole; it takes the place of `RUSTFLAGS` (or
    // `RUSTDOCFLAGS`) and `build.rustflags`, as docs.rs's `rustc-args` and `rustdoc-args` do.
    for (name, variable) in [
        ("rustflags", "CARGO_ENCODED_RUSTFLAGS"),
        ("rustdocflags", "CARGO_ENCODED_RUSTDOCFLAGS"),
    ] {
        if let Some(flags) = d["inputs"].get(name) {
            overrides.insert(variable.to_owned(), strings(flags, &format!("inputs.{name}"))?.join("\u{1f}"));
        }
    }
    let cargo = Cargo {
        cx,
        root,
        program: input(d, "cargoPath", Some("cargo"))?.to_owned(),
        manifest: manifest.to_string_lossy().into_owned(),
        package,
        features,
        switches,
        target: scratch.0.clone(),
        overrides,
    };
    cargo.rustdoc(cargo.package.as_deref(), cargo.selection(false)).map_err(|error| {
        let detail = format!("{error:#}");
        if detail.contains("is not installed") && detail.contains("toolchain") {
            error.context(MISSING)
        } else if detail.contains("only accepted on the nightly") || detail.contains("unstable-options") {
            error.context(NIGHTLY)
        } else {
            error
        }
    })?;
    let documents: Vec<_> = fs::read_dir(scratch.0.join("doc"))
        .context("`cargo rustdoc` wrote no documentation")?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|file| file.extension().is_some_and(|extension| extension == "json"))
        .collect();
    let [document] = documents.as_slice() else {
        bail!(
            "`cargo rustdoc` wrote {} JSON documents; select one library with `inputs.package`",
            documents.len()
        );
    };
    let document = read_rustdoc(document)?;
    let argv = vec![
        cargo.program.clone(),
        "metadata".into(),
        "--no-deps".into(),
        "--format-version".into(),
        "1".into(),
        "--manifest-path".into(),
        cargo.manifest.clone(),
    ];
    let metadata = parse_json(&cargo.run(argv)?).context("`cargo metadata` wrote invalid JSON")?;
    let workspace = metadata["workspace_root"]
        .as_str()
        .context("`cargo metadata` names no workspace root")?;
    let base = within(root, Path::new(workspace))
        .or_else(|| Path::new(manifest_input).parent().map(slashed).filter(|parent| !parent.is_empty()))
        .unwrap_or_else(|| ".".into());
    let (dependencies, limitations) = dependencies(&cargo, &document, &metadata)?;
    Ok(Documentation {
        document,
        dependencies,
        limitations,
        base,
    })
}

/// `directory` relative to `root` (`.` for the root itself), when it is inside it.
fn within(root: &Path, directory: &Path) -> Option<String> {
    let relative = match directory.strip_prefix(root) {
        Ok(relative) => relative.to_path_buf(),
        Err(_) => directory
            .canonicalize()
            .ok()?
            .strip_prefix(root.canonicalize().ok()?)
            .ok()?
            .to_path_buf(),
    };
    let relative = slashed(&relative);
    Some(if relative.is_empty() { ".".into() } else { relative })
}

#[cfg(test)]
mod tests;
