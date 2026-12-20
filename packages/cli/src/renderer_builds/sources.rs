//! Where a custom renderer's package and sources are, the script that builds
//! it, and a scan of its sources.

use std::{ffi::OsStr, io::ErrorKind, path::Path, time::SystemTime};

use serde_json::Value;
use sha2::{Digest, Sha256};

/// A path a definition declares (relative to its project), repository-relative.
fn relative(path: &Value) -> Option<String> {
    let path = path.as_str()?;
    if path.is_empty() || path.starts_with('/') {
        return None;
    }
    crate::project::resolve(path).ok().filter(|path| !path.is_empty())
}

/// What builds a projection's custom renderer in the working tree, and where it writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The renderer package, repository-relative (`.` for the repository's root).
    pub package: String,
    /// The directory the build writes, repository-relative.
    pub output: String,
    /// The argv its package's `renderer.json` declares (`build.command`), run in the package; `None` for a `{bundle}`
    /// named `PACKAGE/dist`, which the package's `watch` or `build` npm script builds.
    pub command: Option<Vec<String>>,
}

impl Plan {
    /// The command, as a person would type it, for a `watch` or `build` npm `script`.
    pub fn display(&self, script: &str) -> String {
        self.command
            .as_ref()
            .map_or_else(|| format!("npm run {script}"), |command| command.join(" "))
    }
}

/// What builds a definition's custom renderer in the working tree at `root`, if anything does: its package's
/// `renderer.json` `build` (`{source}`), or its package's npm script (a `{bundle}` named `PACKAGE/dist`). A package
/// whose `renderer.json` gives `output`, or can't be read, builds nothing.
pub fn renderer_plan(root: &Path, definition: &Value) -> Option<Plan> {
    if let Some(source) = definition["renderer"]["source"].as_str() {
        // A package at the repository's root (`"."`, or `".."` from a nested project) is `.`.
        let package = crate::project::resolve(source)
            .ok()
            .map(|package| if package.is_empty() { ".".to_owned() } else { package })?;
        let file = root.join(crate::renderer_source::join(&package, crate::renderer_source::SOURCE_FILE));
        let bytes = std::fs::read(file).ok()?;
        let build = crate::renderer_source::parse_bytes(&bytes).ok()?.build?;
        return Some(Plan {
            output: crate::renderer_source::join(&package, &build.output),
            package,
            command: Some(build.command),
        });
    }
    let package = renderer_package(definition)?;
    Some(Plan {
        output: crate::renderer_source::join(&package, "dist"),
        package,
        command: None,
    })
}

/// The package a custom renderer's bundle is built from: the bundle's
/// directory's parent when the bundle is a `dist` directory, as
/// `projections init --renderer custom` scaffolds it.
pub fn renderer_package(definition: &Value) -> Option<String> {
    let bundle = relative(&definition["renderer"]["bundle"])?;
    let mut parts: Vec<&str> = bundle.split('/').collect();
    if parts.pop() != Some("dist") {
        return None;
    }
    Some(if parts.is_empty() { ".".to_owned() } else { parts.join("/") })
}

/// The renderer's sources, repository-relative: its declared `sources` (relative to its project), else its package
/// (less the output `plan` writes, which a scan skips) for a `{source}`, or its package's `src` for a `{bundle}`.
pub fn plan_sources(definition: &Value, plan: &Plan) -> Vec<String> {
    let declared: Vec<String> = definition["renderer"]["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(relative)
        .collect();
    if !declared.is_empty() || plan.command.is_none() {
        return if declared.is_empty() {
            renderer_sources(definition)
        } else {
            declared
        };
    }
    vec![plan.package.clone()]
}

/// The renderer's sources, repository-relative: its declared `sources` (relative
/// to its project), else its package's `src`.
pub fn renderer_sources(definition: &Value) -> Vec<String> {
    let declared: Vec<String> = definition["renderer"]["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(relative)
        .collect();
    if !declared.is_empty() {
        return declared;
    }
    renderer_package(definition)
        .map(|package| {
            vec![if package == "." {
                "src".to_owned()
            } else {
                format!("{package}/src")
            }]
        })
        .unwrap_or_default()
}

/// The script that builds it: `watch` (started once, rebuilding on every save), else `build`.
pub fn build_script(scripts: &Value) -> Option<(&'static str, bool)> {
    if scripts["watch"].is_string() {
        Some(("watch", true))
    } else if scripts["build"].is_string() {
        Some(("build", false))
    } else {
        None
    }
}

/// How much of a renderer's sources a [`Scan`] saw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Coverage {
    /// Every entry: the scan says exactly what the sources are.
    Complete,
    /// It stopped at [`MAX_SCANNED_ENTRIES`](super::constants::MAX_SCANNED_ENTRIES): a change past it is invisible.
    Incomplete,
    /// An entry couldn't be read (the first, and why): a change to it is invisible.
    Failed(String),
}

/// What a scan of a renderer's sources saw: a digest of the declared paths and every entry under them (its path
/// relative to the repository, its kind, and a file's size and modification time), skipping dependencies, build
/// output and hidden entries, and the newest file's modification time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Scan {
    pub digest: String,
    pub newest: Option<SystemTime>,
    pub coverage: Coverage,
}

/// Whether a renderer's sources changed between two scans.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Difference {
    Same,
    Changed,
    /// Neither scan saw everything, and what they saw is the same: what they didn't see may have changed.
    Unknown,
}

impl Scan {
    pub fn complete(&self) -> bool {
        self.coverage == Coverage::Complete
    }

    /// Two scans that differ in what they saw, or in how much, prove a change; only two complete scans that agree
    /// prove there was none.
    pub fn compare(&self, now: &Scan) -> Difference {
        if self.digest != now.digest || self.coverage != now.coverage {
            return Difference::Changed;
        }
        if self.complete() {
            return Difference::Same;
        }
        Difference::Unknown
    }
}

/// Scans the given repository-relative paths, visiting at most `limit` entries and skipping the repository-relative
/// paths in `excluded` (a build's own output).
pub(super) fn scan(root: &Path, paths: &[String], excluded: &[String], limit: usize) -> Scan {
    walk(root, paths, excluded, limit, false)
}

/// Scans a bundle: its files' contents rather than their sizes and times, since what it shows is what matters, and a
/// rewrite can keep both.
pub(super) fn bundle_scan(root: &Path, paths: &[String], limit: usize) -> Scan {
    walk(root, paths, &[], limit, true)
}

fn walk(root: &Path, paths: &[String], excluded: &[String], limit: usize, contents: bool) -> Scan {
    let mut walk = Walk {
        hasher: Sha256::new(),
        newest: None,
        left: limit,
        coverage: Coverage::Complete,
        contents,
        excluded: excluded.iter().map(|path| path.as_bytes().to_vec()).collect(),
    };
    for path in paths {
        walk.hasher.update(b"root\0");
        walk.hasher.update(path.as_bytes());
        walk.hasher.update([0]);
        walk.visit(&root.join(path), path.as_bytes());
    }
    Scan {
        digest: format!("{:x}", walk.hasher.finalize()),
        newest: walk.newest,
        coverage: walk.coverage,
    }
}

/// Entries skipped wherever they are: dependencies, build output and hidden entries.
fn skipped(name: &OsStr) -> bool {
    name == "node_modules" || name == "dist" || name.as_encoded_bytes().starts_with(b".")
}

/// A time as signed nanoseconds from the Unix epoch, for the digest.
fn nanoseconds(time: Option<SystemTime>) -> i128 {
    match time.map(|time| time.duration_since(SystemTime::UNIX_EPOCH)) {
        Some(Ok(after)) => after.as_nanos() as i128,
        Some(Err(before)) => -(before.duration().as_nanos() as i128),
        None => i128::MIN,
    }
}

struct Walk {
    hasher: Sha256,
    newest: Option<SystemTime>,
    left: usize,
    coverage: Coverage,
    /// Hash each file's contents, not its size and time.
    contents: bool,
    /// Repository-relative paths it skips.
    excluded: Vec<Vec<u8>>,
}

impl Walk {
    /// Records the first unreadable entry; it outranks running out of entries.
    fn fail(&mut self, relative: &[u8], error: &std::io::Error) {
        if !matches!(self.coverage, Coverage::Failed(_)) {
            self.coverage = Coverage::Failed(format!("{}: {error}", String::from_utf8_lossy(relative)));
        }
    }

    fn visit(&mut self, path: &Path, relative: &[u8]) {
        if self.left == 0 {
            if self.coverage == Coverage::Complete {
                self.coverage = Coverage::Incomplete;
            }
            return;
        }
        self.left -= 1;
        self.hasher.update(relative);
        self.hasher.update([0]);
        let metadata = match std::fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            // Not there (a declared source not yet written, or one removed as it was read) is what it is.
            Err(error) if error.kind() == ErrorKind::NotFound => {
                self.hasher.update(b"missing\0");
                return;
            }
            Err(error) => {
                self.fail(relative, &error);
                return;
            }
        };
        if metadata.is_file() {
            let modified = metadata.modified().ok();
            self.hasher.update(b"file\0");
            if self.contents {
                let mut contents = Sha256::new();
                match std::fs::File::open(path).and_then(|mut file| std::io::copy(&mut file, &mut contents)) {
                    Ok(_) => self.hasher.update(contents.finalize()),
                    Err(error) => self.fail(relative, &error),
                }
            } else {
                self.hasher.update(metadata.len().to_le_bytes());
                self.hasher.update(nanoseconds(modified).to_le_bytes());
            }
            if modified > self.newest {
                self.newest = modified;
            }
        } else if metadata.is_symlink() {
            self.hasher.update(b"link\0");
            match std::fs::read_link(path) {
                Ok(target) => self.hasher.update(target.as_os_str().as_encoded_bytes()),
                Err(error) => self.fail(relative, &error),
            }
        } else if metadata.is_dir() {
            self.hasher.update(b"directory\0");
            let entries = match std::fs::read_dir(path) {
                Ok(entries) => entries,
                Err(error) => {
                    self.fail(relative, &error);
                    return;
                }
            };
            let mut names = Vec::new();
            for entry in entries {
                match entry {
                    Ok(entry) => names.push(entry.file_name()),
                    Err(error) => self.fail(relative, &error),
                }
            }
            names.sort();
            for name in names.iter().filter(|name| !skipped(name)) {
                let mut child = relative.to_vec();
                child.push(b'/');
                child.extend_from_slice(name.as_encoded_bytes());
                // A package at the repository's root is scanned as `.`: its output is named without the `./`.
                if self
                    .excluded
                    .iter()
                    .any(|excluded| excluded == child.strip_prefix(b"./").unwrap_or(&child))
                {
                    continue;
                }
                self.visit(&path.join(name), &child);
                if self.coverage == Coverage::Incomplete {
                    return;
                }
            }
        } else {
            self.hasher.update(b"other\0");
        }
    }
}
