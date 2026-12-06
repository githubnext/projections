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
mod tests {
    use super::*;
    use projections_extractor_sdk::{Output, testing};
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    type Run = (Vec<String>, BTreeMap<String, String>);

    /// A trusted context whose `cargo rustdoc` writes the fixture's JSON, or, on a
    /// stable toolchain, refuses `-Z`, and whose `cargo metadata` names `root` as
    /// the workspace root. Runs are recorded in `runs`.
    fn context(root: &Path, definition: Value, stable: bool, runs: Arc<Mutex<Vec<Run>>>) -> Context {
        let workspace = root.to_path_buf();
        testing::trusted(root, definition).with_tools(move |call| {
            let (argv, environment) = (call.argv, call.environment);
            runs.lock().unwrap().push((argv.to_vec(), environment.clone()));
            if stable {
                bail!("error: the option `Z` is only accepted on the nightly compiler");
            }
            if argv[1] == "metadata" {
                return Ok(Output {
                    stdout: json!({"workspace_root": workspace}).to_string(),
                    stderr: String::new(),
                });
            }
            let target = &argv[argv.iter().position(|arg| arg == "--target-dir").unwrap() + 1];
            fs::create_dir_all(Path::new(target).join("doc"))?;
            fs::write(
                Path::new(target).join("doc/fixture.json"),
                include_str!("../tests/fixtures/minimal.json"),
            )?;
            Ok(Output {
                stdout: String::new(),
                stderr: String::new(),
            })
        })
    }

    fn scratch_root() -> PathBuf {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../target/rust-public-api-unit-tests")
            .join(format!(
                "{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            ));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"fixture\"\n").unwrap();
        root.canonicalize().unwrap()
    }

    #[test]
    fn runs_cargo_rustdoc_with_the_selected_toolchain_and_reads_its_json() {
        let root = scratch_root();
        let runs = Arc::default();
        let definition = json!({"id": "api", "extractor": ID, "inputs": {"toolchain": "nightly-2026-09-17", "features": ["serde"], "noDefaultFeatures": true,
            "rustflags": ["--cfg", "acme_unstable"], "rustdocflags": ["--cfg", "docsrs", "--cfg", "acme_unstable"]}});
        let extraction = collect(&context(&root, definition, false, Arc::clone(&runs))).unwrap();
        assert_eq!(extraction["metadata"]["ecosystem"], "rust");
        let runs = runs.lock().unwrap();
        let (argv, environment) = &runs[0];
        assert_eq!(argv[..3], ["cargo", "rustdoc", "--lib"]);
        assert!(argv.windows(2).any(|pair| pair == ["--features", "serde"]));
        assert!(argv.contains(&"--no-default-features".to_owned()));
        assert_eq!(argv[argv.len() - 5..], ["--", "-Z", "unstable-options", "--output-format", "json"]);
        assert_eq!(environment["RUSTUP_TOOLCHAIN"], "nightly-2026-09-17");
        assert_eq!(environment["RUSTUP_AUTO_INSTALL"], "0");
        // Flags reach rustc and rustdoc as Cargo's encoded lists, for every crate documented.
        assert_eq!(environment["CARGO_ENCODED_RUSTFLAGS"], "--cfg\u{1f}acme_unstable");
        assert_eq!(
            environment["CARGO_ENCODED_RUSTDOCFLAGS"],
            "--cfg\u{1f}docsrs\u{1f}--cfg\u{1f}acme_unstable"
        );
        assert!(
            runs.iter()
                .all(|(_, environment)| environment["CARGO_ENCODED_RUSTFLAGS"] == "--cfg\u{1f}acme_unstable")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_workspace_members_evidence_is_relative_to_the_workspace_root() {
        let root = scratch_root();
        fs::create_dir_all(root.join("crates/fixture")).unwrap();
        fs::write(root.join("crates/fixture/Cargo.toml"), "[package]\nname = \"fixture\"\n").unwrap();
        let runs: Arc<Mutex<Vec<Run>>> = Arc::default();
        // Cargo runs rustdoc in the workspace root, so the span is `src/lib.rs` there, not under the member.
        let definition = json!({"id": "api", "extractor": ID, "inputs": {"manifestPath": "crates/fixture/Cargo.toml"}});
        let extraction = collect(&context(&root, definition, false, Arc::clone(&runs))).unwrap();
        let hello = extraction["entities"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entity| entity["id"] == "rust:fixture::hello")
            .unwrap();
        assert_eq!(hello["evidence"][0]["source"], "src/lib.rs");
        let runs = runs.lock().unwrap();
        assert_eq!(runs[1].0[1..4], ["metadata", "--no-deps", "--format-version"]);
        assert!(Path::new(runs[1].0.last().unwrap()).ends_with("crates/fixture/Cargo.toml"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_stable_toolchain_reports_the_nightly_requirement() {
        let root = scratch_root();
        let definition = json!({"id": "api", "extractor": ID, "inputs": {}});
        let error = format!("{:#}", collect(&context(&root, definition, true, Arc::default())).unwrap_err());
        assert!(error.contains("requires a nightly toolchain"), "{error}");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_revision_without_the_package_has_no_api_and_runs_nothing() {
        let root = scratch_root();
        let runs: Arc<Mutex<Vec<Run>>> = Arc::default();
        // A crate a change adds: the workspace is there, the package isn't yet.
        let definition = json!({"id": "api", "extractor": ID, "inputs": {"toolchain": "nightly", "package": "acme-new"}});
        let cx = context(&root, definition, false, Arc::clone(&runs));
        let extraction = cx.finish(collect(&cx).unwrap()).unwrap();
        assert_eq!(extraction["entities"], json!([]));
        assert_eq!(extraction["presence"], "absent");
        assert_eq!(extraction["missingInputs"], json!(["acme-new"]));
        projections_extractor_sdk::normalize_extraction(&extraction).unwrap();
        assert!(runs.lock().unwrap().is_empty());
        // Without the manifest, the whole crate is absent.
        let definition = json!({"id": "api", "extractor": ID, "inputs": {"manifestPath": "missing/Cargo.toml"}});
        let cx = context(&root, definition, false, Arc::clone(&runs));
        let extraction = cx.finish(collect(&cx).unwrap()).unwrap();
        assert_eq!(
            (extraction["presence"].as_str(), extraction["missingInputs"].clone()),
            (Some("absent"), json!(["missing/Cargo.toml"]))
        );
        // The package is declared, in either quotes: cargo runs for it.
        fs::create_dir_all(root.join("crates/new")).unwrap();
        fs::write(root.join("crates/new/Cargo.toml"), "[package]\nname = 'acme-new' # added\n").unwrap();
        let definition = json!({"id": "api", "extractor": ID, "inputs": {"toolchain": "nightly", "package": "acme-new"}});
        collect(&context(&root, definition, false, Arc::clone(&runs))).unwrap();
        assert!(runs.lock().unwrap()[0].0.windows(2).any(|pair| pair == ["--package", "acme-new"]));
        assert_eq!(package_name("[workspace]\n[dependencies]\nname = \"x\"\n"), None);
        fs::remove_dir_all(root).unwrap();
    }

    /// A trusted context for `tests/fixtures/glob-reexport`'s facade, whose
    /// `cargo metadata` makes `facade-inner` a workspace member or not, and
    /// whose `cargo rustdoc` for it fails when `documented` is false.
    fn workspace(root: &Path, definition: Value, member: bool, documented: bool, runs: Arc<Mutex<Vec<Run>>>) -> Context {
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"facade\"\n").unwrap();
        let workspace = root.to_path_buf();
        testing::trusted(root, definition).with_tools(move |call| {
            let argv = call.argv.to_vec();
            runs.lock().unwrap().push((argv.clone(), call.environment.clone()));
            let output = |stdout: String| Output { stdout, stderr: String::new() };
            if argv[1] == "metadata" {
                let (facade, inner) = ("path+file:///w/facade#0.1.0", "path+file:///w/inner#facade-inner@0.1.0");
                let members = if member { vec![facade, inner] } else { vec![facade] };
                return Ok(output(
                    json!({
                        "packages": [
                            {"id": facade, "name": "facade", "version": "0.1.0", "targets": [{"name": "facade", "kind": ["lib"]}]},
                            {"id": inner, "name": "facade-inner", "version": "0.1.0", "targets": [{"name": "facade_inner", "kind": ["lib"]}]}
                        ],
                        "workspace_members": members,
                        "workspace_root": workspace,
                        "resolve": {"root": null, "nodes": [
                            {"id": facade, "deps": [{"name": "inner", "pkg": inner}], "features": ["serde"]},
                            {"id": inner, "deps": [], "features": ["color", "default"]}
                        ]}
                    })
                    .to_string(),
                ));
            }
            let package = argv.iter().position(|arg| arg == "--package").map_or("facade", |at| argv[at + 1].as_str());
            let (file, document) = match package {
                "facade" => ("facade.json", model::glob_fixture::facade()),
                _ if documented => ("facade_inner.json", model::glob_fixture::inner()),
                _ => bail!("error: could not document `facade-inner`"),
            };
            let target = Path::new(&argv[argv.iter().position(|arg| arg == "--target-dir").unwrap() + 1]).join("doc");
            fs::create_dir_all(&target)?;
            fs::write(target.join(file), document.to_string())?;
            Ok(output(String::new()))
        })
    }

    #[test]
    fn glob_re_exports_of_another_crate_document_it_with_the_features_cargo_resolves() {
        let root = scratch_root();
        let runs: Arc<Mutex<Vec<Run>>> = Arc::default();
        let definition =
            json!({"id": "api", "extractor": ID, "inputs": {"toolchain": "nightly", "package": "facade", "features": ["serde"]}});
        let extraction = collect(&workspace(&root, definition, true, true, Arc::clone(&runs))).unwrap();
        assert!(
            extraction["entities"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entity| entity["id"] == "rust:facade::builder::ArgGroup")
        );
        assert!(extraction["metadata"].get("limitations").is_none());
        let runs = runs.lock().unwrap();
        let argv: Vec<&[String]> = runs.iter().map(|(argv, _)| argv.as_slice()).collect();
        assert_eq!(argv.len(), 4);
        // After the crate's `cargo rustdoc`, its workspace root, then the dependency graph.
        assert!(argv[1].contains(&"--no-deps".to_owned()));
        // Without a package to select, `cargo metadata` takes the documented package's features by its name.
        assert!(argv[2].windows(2).any(|pair| pair == ["--features", "facade/serde"]));
        // A workspace member documented alone would have only its default features: it gets the resolved ones.
        assert!(argv[3].windows(2).any(|pair| pair == ["--package", "facade-inner@0.1.0"]));
        assert!(argv[3].windows(2).any(|pair| pair == ["--features", "color,default"]));
        assert!(argv[3].contains(&"--no-default-features".to_owned()));
        assert_eq!(runs[3].1["RUSTUP_TOOLCHAIN"], "nightly");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_crate_that_cannot_be_documented_leaves_its_glob_re_export_as_a_limitation() {
        let root = scratch_root();
        let runs: Arc<Mutex<Vec<Run>>> = Arc::default();
        // No `inputs.package`, as for a virtual manifest's default member: `cargo metadata` has no root to start from.
        let definition = json!({"id": "api", "extractor": ID, "inputs": {"toolchain": "nightly"}});
        let extraction = collect(&workspace(&root, definition, false, false, Arc::clone(&runs))).unwrap();
        assert!(
            extraction["entities"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entity| entity["id"] == "rust:facade::*")
        );
        assert_eq!(
            extraction["metadata"]["limitations"],
            json!([
                "`pub use inner::*` in `facade` is not expanded: no rustdoc JSON for crate `facade_inner`",
                "crate `facade_inner` was not documented: `cargo rustdoc` failed for `facade-inner@0.1.0`"
            ])
        );
        // Cargo refuses features for a package outside the workspace, and unifies them itself.
        assert!(!runs.lock().unwrap()[3].0.iter().any(|arg| arg.contains("feature")));
        fs::remove_dir_all(root).unwrap();
    }

    /// A trusted context for a facade whose rustdoc JSON is `facade`, in a workspace with the member `facade-serve`
    /// and the registry crate `http`, which must never be documented.
    fn named_workspace(root: &Path, facade: Value, runs: Arc<Mutex<Vec<Run>>>) -> Context {
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"facade\"\n").unwrap();
        let workspace = root.to_path_buf();
        let definition = json!({"id": "api", "extractor": ID, "inputs": {"toolchain": "nightly", "package": "facade"}});
        testing::trusted(root, definition).with_tools(move |call| {
            let argv = call.argv.to_vec();
            runs.lock().unwrap().push((argv.clone(), call.environment.clone()));
            let output = |stdout: String| Output { stdout, stderr: String::new() };
            let (facade_id, serve, http) = (
                "path+file:///w/facade#0.1.0",
                "path+file:///w/serve#facade-serve@0.1.0",
                "registry+https://github.com/rust-lang/crates.io-index#http@1.0.0",
            );
            let package = |id: &str, name: &str, version: &str| {
                json!({"id": id, "name": name, "version": version, "targets": [{"name": name.replace('-', "_"), "kind": ["lib"]}]})
            };
            if argv[1] == "metadata" {
                let mut packages = vec![package(facade_id, "facade", "0.1.0"), package(serve, "facade-serve", "0.1.0")];
                if !argv.contains(&"--no-deps".to_owned()) {
                    packages.push(package(http, "http", "1.0.0"));
                }
                return Ok(output(
                    json!({
                        "packages": packages,
                        "workspace_members": [facade_id, serve],
                        "workspace_root": workspace,
                        "resolve": {"root": null, "nodes": [
                            {"id": facade_id, "deps": [{"name": "serve", "pkg": serve}, {"name": "http", "pkg": http}], "features": []},
                            {"id": serve, "deps": [], "features": []},
                            {"id": http, "deps": [], "features": []}
                        ]}
                    })
                    .to_string(),
                ));
            }
            let package = argv.iter().position(|arg| arg == "--package").map_or("facade", |at| argv[at + 1].as_str());
            let (file, document) = match package {
                "facade" => ("facade.json", facade.clone()),
                "facade-serve@0.1.0" => ("facade_serve.json", model::glob_fixture::serve()),
                other => bail!("`{other}` is not a workspace crate, and must not be documented"),
            };
            let target = Path::new(&argv[argv.iter().position(|arg| arg == "--target-dir").unwrap() + 1]).join("doc");
            fs::create_dir_all(&target)?;
            fs::write(target.join(file), document.to_string())?;
            Ok(output(String::new()))
        })
    }

    #[test]
    fn named_re_exports_document_workspace_crates_and_leave_registry_crates_opaque() {
        let root = scratch_root();
        let runs: Arc<Mutex<Vec<Run>>> = Arc::default();
        let extraction = collect(&named_workspace(&root, model::glob_fixture::named_facade(), Arc::clone(&runs))).unwrap();
        let kind = |id: &str| {
            extraction["entities"]
                .as_array()
                .unwrap()
                .iter()
                .find(|entity| entity["id"] == id)
                .map(|entity| entity["kind"].clone())
        };
        assert_eq!(kind("rust:facade::Limiter"), Some(json!("struct")));
        assert_eq!(kind("rust:facade::Status"), Some(json!("re-export")));
        assert!(extraction["metadata"].get("limitations").is_none());
        {
            let runs = runs.lock().unwrap();
            let packages: Vec<Option<&str>> = runs
                .iter()
                .map(|(argv, _)| argv.windows(2).find(|pair| pair[0] == "--package").map(|pair| pair[1].as_str()))
                .collect();
            assert_eq!(packages, [Some("facade"), None, None, Some("facade-serve@0.1.0")]);
            // A member documented alone gets the features the workspace resolves for it.
            assert!(runs[3].0.contains(&"--no-default-features".to_owned()));
        }

        // Re-exporting only a registry crate's items by name needs no dependency graph.
        let mut facade = model::glob_fixture::named_facade();
        facade["index"]["0"]["inner"]["module"]["items"] = json!([2]);
        facade["index"].as_object_mut().unwrap().remove("1");
        runs.lock().unwrap().clear();
        let extraction = collect(&named_workspace(&root, facade, Arc::clone(&runs))).unwrap();
        assert!(
            extraction["entities"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entity| entity["id"] == "rust:facade::Status")
        );
        assert_eq!(runs.lock().unwrap().len(), 2);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn importing_rustdoc_json_needs_no_trust() {
        assert!(!requires_trust(&json!({"rustdocJson": "api.json"})));
        assert!(requires_trust(&json!({})));
    }
}
