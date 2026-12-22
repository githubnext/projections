//! The package and the local packages it depends on inside the project, each with its manifest, and how the manifests
//! are read.

use crate::constants::{MANIFEST, VARIANT_EXTENSION, VARIANT_PREFIX};
use crate::options;
use anyhow::{Context as _, Result};
use projections_extractor_sdk::{Context, Diagnostic, Scratch, basename, fail, parent, path};
use projections_extractor_swift_support::failure::failing;
use projections_extractor_swift_support::manifest::{Manifest, Source, dump, statics};
use serde_json::{Value, json};
use std::collections::{BTreeSet, VecDeque};

/// How the manifests are read, from `inputs.manifest` and `inputs.manifestJsonPath` ([`crate::mode`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Read `Package.swift` without running it.
    Static,
    /// Run `swift` (`swift package dump-package`) for each package, with trust.
    DumpPackage { swift: String },
    /// Import the root package's dump-package output from this project-relative file; local packages are read
    /// statically.
    Imported(String),
}

/// How a package's manifest was read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Read {
    /// From `Package.swift`, without running it.
    Static,
    /// By SwiftPM, which compiled and ran it.
    DumpPackage,
    /// From dump-package output the definition names.
    Imported,
}

impl Read {
    /// How `metadata.packages` says it was read: `static`, `dump-package` or `imported`.
    pub fn name(self) -> &'static str {
        match self {
            Read::Static => "static",
            Read::DumpPackage => "dump-package",
            Read::Imported => "imported",
        }
    }
}

/// One package the project holds, with its manifest.
#[derive(Clone, Debug)]
pub struct Package {
    /// The package's project-relative directory; empty for the project's root.
    pub dir: String,
    /// Its directory relative to the root package's: `.` for the root package.
    pub place: String,
    pub manifest: Manifest,
    /// How its manifest was read.
    pub how: Read,
}

impl Package {
    /// The directory as IDs show it, relative to the root package's.
    pub fn place(&self) -> &str {
        &self.place
    }

    /// Its entry in `metadata.packages`: its path, name, tools version and how its manifest was read.
    pub fn describe(&self) -> Value {
        json!({"path": if self.dir.is_empty() { "." } else { &self.dir }, "name": self.manifest.name, "toolsVersion": self.manifest.tools_version, "manifest": self.how.name()})
    }
}

/// `name` in the project-relative directory `dir` (empty or `.` for the project's root).
pub fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() || dir == "." {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

/// The package in the project-relative directory `root` (`.` for the project's root) and, breadth first, every local
/// package it depends on that is inside the project, each read as `mode` says. `root` and `mode` are checked, and `root`
/// normalized, as `inputs.root` and the mode's inputs are ([`crate::options`]), before anything is read.
pub fn read(cx: &Context, root: &str, mode: &Mode) -> Result<Vec<Package>> {
    let root = options::package_root(root)?;
    options::check_mode(mode)?;
    let root = root.as_str();
    let mut queue = VecDeque::from([root.to_owned()]);
    let mut seen = BTreeSet::new();
    let mut packages = Vec::new();
    while let Some(dir) = queue.pop_front() {
        if !seen.insert(dir.clone()) {
            continue;
        }
        let (manifest, how) = match mode {
            Mode::Imported(file) if dir == root => (imported(cx, file)?, Read::Imported),
            Mode::DumpPackage { swift } => (dumped(cx, root, &dir, swift)?, Read::DumpPackage),
            _ => (statically(cx, &dir)?, Read::Static),
        };
        for dependency in &manifest.dependencies {
            if let Source::Local(path) = &dependency.source
                && let Some(local) = local_dir(&dir, path)
                && cx.exists(&join(&local, MANIFEST))?
            {
                queue.push_back(local);
            }
        }
        let place = relative(&dir, root);
        packages.push(Package { dir, place, manifest, how });
    }
    Ok(packages)
}

/// The root package's manifest from the dump-package output in the project-relative `file`.
fn imported(cx: &Context, file: &str) -> Result<Manifest> {
    let read = cx.read_source(file).map_err(|error| {
        failing(
            "The imported manifest can't be read: save it as UTF-8, at most 32 MiB, or export it again",
            Some(file),
            error,
        )
    })?;
    projections_extractor_sdk::parse_json(projections_extractor_sdk::without_bom(&read))
        .context("Cannot read JSON input")
        .and_then(|document| dump::read(&document).context("Not `swift package dump-package` output"))
        .map_err(|error| {
            failing(
                "The imported manifest isn't swift package dump-package output: export it again, or fix inputs.manifestJsonPath",
                Some(file),
                error,
            )
        })
}

/// The manifest in `dir`, read without running it.
pub fn statically(cx: &Context, dir: &str) -> Result<Manifest> {
    let file = join(dir, MANIFEST);
    let source = cx.read_source(&file).map_err(|error| {
        failing(
            "A Package.swift can't be read: save it as UTF-8, at most 32 MiB",
            Some(&file),
            error,
        )
    })?;
    statics::read(&source).map_err(|error| {
        let line = error.line.map(|line| line as u64);
        fail(
            "A Package.swift can't be read without running it: set inputs.manifest to dump-package to have SwiftPM evaluate it \
             (requires --trust), or import swift package dump-package output with inputs.manifestJsonPath",
            Some(Diagnostic::new(error.message).at(file, line)),
        )
    })
}

/// SwiftPM's own evaluation of the manifest in `dir`, which compiles and runs it. A relative `swift` (`./bin/swift`)
/// is from the root package's directory `top`, wherever a local package's manifest is dumped.
pub fn dumped(cx: &Context, top: &str, dir: &str, swift: &str) -> Result<Manifest> {
    cx.require_trust().map_err(|error| {
        failing(
            "Evaluating the manifest with swift package dump-package runs the project's code, so it needs trust: review the projection, then pass --trust",
            None,
            error,
        )
    })?;
    let root = cx.root();
    let package = path(root, if dir.is_empty() { "." } else { dir }, false, false)?;
    let scratch = Scratch::temporary("swiftpm")?;
    let resolved;
    // A rooted path (`/opt/swift/bin/swift`, which isn't absolute on Windows) is left as it is.
    let swift = if swift.contains(['/', '\\']) && !std::path::Path::new(swift).has_root() {
        resolved = root
            .join(if top.is_empty() { "." } else { top })
            .join(swift)
            .to_string_lossy()
            .into_owned();
        resolved.as_str()
    } else {
        swift
    };
    let document = cx
        .tool(swift)
        .args(["package", "--package-path"])
        .arg(package.to_string_lossy())
        .arg("--scratch-path")
        .arg(scratch.0.to_string_lossy())
        .arg("dump-package")
        .dir(&package)
        .purpose("Evaluating the Swift package's manifest")
        .run_json()?;
    let manifest = join(dir, MANIFEST);
    dump::read(&document)
        .context("Not the `swift package dump-package` output this extractor reads")
        .map_err(|error| failing(projections_extractor_swift_support::failure::UNREAD_DUMP, Some(&manifest), error))
}

/// The project-relative directory a local dependency's `path` names from the package in `dir`, when it's inside the
/// project.
pub fn local_dir(dir: &str, path: &str) -> Option<String> {
    if path.starts_with('/') {
        return None;
    }
    let mut parts: Vec<&str> = dir.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// `dir` relative to `root`, both project-relative: `.` when they're the same.
fn relative(dir: &str, root: &str) -> String {
    let split = |path: &str| {
        path.split('/')
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let (dir, root) = (split(dir), split(root));
    let common = dir.iter().zip(&root).take_while(|(a, b)| a == b).count();
    let mut parts = vec!["..".to_owned(); root.len() - common];
    parts.extend(dir[common..].iter().cloned());
    if parts.is_empty() { ".".into() } else { parts.join("/") }
}

/// What reading the manifests statically leaves out: version-specific manifests (`Package@swift-6.0.swift`) a matching
/// toolchain uses instead.
pub fn limitations(cx: &Context, packages: &[Package]) -> Result<Vec<String>> {
    let mut limitations = Vec::new();
    for package in packages.iter().filter(|package| package.how == Read::Static) {
        let variants: Vec<&str> = cx
            .files()?
            .iter()
            .filter(|file| parent(file) == package.dir && basename(file).starts_with(VARIANT_PREFIX) && file.ends_with(VARIANT_EXTENSION))
            .map(|file| basename(file))
            .collect();
        if !variants.is_empty() {
            limitations.push(format!(
                "{} also has {}, which SwiftPM uses instead of Package.swift with a matching toolchain; set `inputs.manifest` to \"dump-package\" to read the one it picks.",
                if package.dir.is_empty() { "." } else { &package.dir },
                variants.join(", ")
            ));
        }
    }
    Ok(limitations)
}
