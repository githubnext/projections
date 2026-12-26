//! A copy of the files an extractor may read with no link in it, for an extractor whose runtime can't read without
//! following links on this operating system (the Java SDK on Java 17 to 21, on Windows and macOS), as its definition's
//! `extractor.linkFree` declares: `repository.linkFree` in its request
//! ([0072](../../../../../.decisions/0072-runner-gives-a-link-free-copy.md)).
//!
//! The copy is made by a walk that holds each directory open and opens the next name relative to it, never following a
//! link, so nothing swapped in while it runs can lead it out of the revision; only regular files are copied.

use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::{
    MAX_FILES,
    capture::{copy_limit, copy_limit_text},
    constants::NOTED_PATHS,
    placement::Placement,
    scope::within,
};

#[cfg(unix)]
#[path = "unix.rs"]
mod walk;
#[cfg(windows)]
#[path = "windows.rs"]
mod walk;

use walk::Directory;

/// What opening a name in a directory found.
pub(super) enum Opened<T> {
    Found(T),
    /// Nothing by that name.
    Missing,
    /// A symlink, a junction or another reparse point, or a special file: left out of the copy.
    Refused,
}

/// Whether `definition` declares a link-free copy (`extractor.linkFree`) for this operating system.
pub(super) fn declared(definition: &Value) -> bool {
    definition["extractor"]["linkFree"]
        .as_array()
        .is_some_and(|systems| systems.iter().any(|system| system == std::env::consts::OS))
}

/// A link-free copy, removed when dropped.
pub(super) struct LinkFree {
    directory: TempDir,
    /// The paths left out because they, or a directory on the way to them, were a link or a special file.
    omitted: Vec<String>,
}

impl LinkFree {
    pub(super) fn root(&self) -> &Path {
        self.directory.path()
    }

    /// What the extraction's limitations say about the copy.
    pub(super) fn limitation(&self) -> String {
        let read = "The extractor read the revision's files from a copy with no links in it (extractor.linkFree)";
        let named = self.omitted.iter().take(NOTED_PATHS).map(String::as_str).collect::<Vec<_>>().join(", ");
        match (self.omitted.len(), self.omitted.len().saturating_sub(NOTED_PATHS)) {
            (0, _) => format!("{read}."),
            (_, 0) => format!("{read}; these links or special files were left out of it: {named}."),
            (_, more) => format!("{read}; these links or special files were left out of it: {named} and {more} more."),
        }
    }
}

impl Placement {
    /// When `definition` declares a link-free copy for this operating system and the revision is on disk, makes it,
    /// holds it until the run is recorded and says so among the limitations: the request's `repository.linkFree`.
    pub(super) fn link_free(&mut self, definition: &Value, cancelled: &dyn Fn() -> Result<()>) -> Result<Option<Value>> {
        let (Some(root), Some(files)) = (&self.root, &self.files) else {
            return Ok(None);
        };
        if !declared(definition) {
            return Ok(None);
        }
        let listed: Vec<String> = serde_json::from_slice(&fs::read(files.path())?).context("The revision's file list")?;
        let mut paths: Vec<String> = match &self.scope {
            Some(scope) => listed.into_iter().filter(|path| within(scope, path)).collect(),
            None => listed,
        };
        paths.extend(self.build_outputs.iter().filter_map(|output| output["path"].as_str()).map(str::to_owned));
        let copy = copy(root, paths, cancelled)?;
        let request = json!({"root": copy.root()});
        self.limitations.push(copy.limitation());
        self._scratch.push(copy.directory);
        Ok(Some(request))
    }
}

/// Why a copy can't be made, and what to do instead.
fn too_large(what: &str) -> String {
    format!(
        "A copy with no links in it (extractor.linkFree) holds at most {what}: narrow it with execution.scope, or run the extractor where it reads without following links itself (the Java SDK on Java 22 or newer)"
    )
}

/// Copies `paths` (repository-relative, `/`-separated) from under `root` into a new private directory, at the same
/// relative paths: only regular files, each read through directories held open, none of them a link. A path that is a
/// link or a special file, or is below one, is left out and named; one that is missing is left out silently, as the
/// extractor would find it missing under `root`. At most [`MAX_FILES`] paths, and the copy limit's bytes.
pub(super) fn copy(root: &Path, mut paths: Vec<String>, cancelled: &dyn Fn() -> Result<()>) -> Result<LinkFree> {
    paths.sort_unstable();
    paths.dedup();
    ensure!(paths.len() <= MAX_FILES, "{}, and this revision lists {}", too_large(&format!("{MAX_FILES} files")), paths.len());
    let directory = tempfile::Builder::new().prefix("projections-link-free-").tempdir()?;
    let top = Directory::root(root).with_context(|| format!("Cannot open {}", root.display()))?;
    let mut copier = Copier {
        target: directory.path().to_path_buf(),
        held: Vec::new(),
        omitted: Vec::new(),
        bytes: 0,
    };
    for path in &paths {
        cancelled()?;
        copier.copy(&top, path).with_context(|| format!("Cannot copy {path} without following links"))?;
    }
    Ok(LinkFree {
        directory,
        omitted: copier.omitted,
    })
}

/// The state of one [`copy`]: the directories below the root held open for the path before (each `None` when it was
/// missing or refused), what was left out, and the bytes copied so far.
struct Copier {
    target: PathBuf,
    held: Vec<(String, Option<Directory>)>,
    omitted: Vec<String>,
    bytes: u64,
}

impl Copier {
    fn copy(&mut self, top: &Directory, path: &str) -> Result<()> {
        let segments: Vec<&str> = path.split('/').collect();
        ensure!(
            segments.iter().all(|segment| !matches!(*segment, "" | "." | "..")),
            "Not a repository-relative path"
        );
        let (name, parents) = segments.split_last().context("An empty path")?;
        // Paths come sorted, so the directories this one shares with the path before stay open.
        let shared = self.held.iter().zip(parents).take_while(|((held, _), parent)| held == *parent).count();
        self.held.truncate(shared);
        for depth in shared..parents.len() {
            let opened = match self.held.last() {
                Some((_, None)) => None,
                Some((_, Some(directory))) => opened_directory(directory, &segments[..=depth], &mut self.omitted)?,
                None => opened_directory(top, &segments[..=depth], &mut self.omitted)?,
            };
            self.held.push((parents[depth].to_owned(), opened));
        }
        let parent = match self.held.last() {
            Some((_, None)) => return Ok(()),
            Some((_, Some(directory))) => directory,
            None => top,
        };
        let file = match parent.file(name)? {
            Opened::Found(file) => file,
            Opened::Missing => return Ok(()),
            Opened::Refused => {
                self.omitted.push(path.to_owned());
                return Ok(());
            }
        };
        let size = file.metadata()?.len();
        self.bytes = self.bytes.saturating_add(size);
        ensure!(self.bytes <= copy_limit() as u64, too_large(&copy_limit_text()));
        let destination = segments.iter().fold(self.target.clone(), |path, segment| path.join(segment));
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        write(file, size, &destination)
    }
}

/// The directory `segments` names, opened in `parent`, or `None` when it is missing or refused (named in `omitted`).
fn opened_directory(parent: &Directory, segments: &[&str], omitted: &mut Vec<String>) -> Result<Option<Directory>> {
    let name = segments.last().context("An empty path")?;
    Ok(match parent.directory(name)? {
        Opened::Found(directory) => Some(directory),
        Opened::Missing => None,
        Opened::Refused => {
            omitted.push(segments.join("/"));
            None
        }
    })
}

/// Writes `file`'s bytes, `size` of them when it was opened, to `destination`: on macOS a clone of it, which shares its
/// blocks until either is written, where the file system can make one.
fn write(file: File, size: u64, destination: &Path) -> Result<()> {
    if walk::clone(&file, destination) {
        return Ok(());
    }
    let mut written = File::create(destination)?;
    // One byte past the size tells a file that grew while it was read.
    let copied = io::copy(&mut file.take(size.saturating_add(1)), &mut written)?;
    ensure!(copied <= size, "It changed while it was copied");
    Ok(())
}

#[cfg(test)]
mod tests;
