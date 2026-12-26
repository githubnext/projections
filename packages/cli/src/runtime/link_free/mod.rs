//! A copy of the files an extractor may read with no link in it, for an extractor whose runtime can't read without
//! following links on this operating system (the Java SDK on Java 17 to 21, on Windows and macOS), as its definition's
//! `extractor.linkFree` declares: `repository.linkFree` in its request
//! ([0072](../../../../../.decisions/0072-runner-gives-a-link-free-copy.md)).
//!
//! Each file is opened with the SDK's [`open_beneath`], which holds each directory on the way open and opens the next
//! name relative to it, never following a link, so nothing swapped in while the copy is made can lead it out of the
//! revision; only regular files are copied.

use std::{
    fs::{self, File},
    io::{self, Read},
    path::Path,
};

use anyhow::{Context, Result, ensure};
use projections_extractor_sdk::open_beneath;
use serde_json::{Value, json};
use tempfile::TempDir;

use super::{
    MAX_FILES,
    capture::{copy_limit, copy_limit_text},
    constants::NOTED_PATHS,
    placement::Placement,
    scope::within,
};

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
        let named = self
            .omitted
            .iter()
            .take(NOTED_PATHS)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(", ");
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
        paths.extend(
            self.build_outputs
                .iter()
                .filter_map(|output| output["path"].as_str())
                .map(str::to_owned),
        );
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
/// relative paths: only regular files, each opened without following a link at any component ([`open_beneath`]). One
/// that is missing is left out silently, as the extractor would find it missing under `root`; one that is a link or a
/// special file, or is below a link, is left out and named. At most [`MAX_FILES`] paths, and the copy limit's bytes.
pub(super) fn copy(root: &Path, mut paths: Vec<String>, cancelled: &dyn Fn() -> Result<()>) -> Result<LinkFree> {
    paths.sort_unstable();
    paths.dedup();
    ensure!(
        paths.len() <= MAX_FILES,
        "{}, and this revision lists {}",
        too_large(&format!("{MAX_FILES} files")),
        paths.len()
    );
    let directory = tempfile::Builder::new().prefix("projections-link-free-").tempdir()?;
    let mut omitted = Vec::new();
    let mut bytes: u64 = 0;
    for path in &paths {
        cancelled()?;
        let file = match open_beneath(root, path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => {
                return Err(error).with_context(|| format!("Cannot copy {path} without following links"));
            }
            // A link at the file or on the way to it, or something other than a regular file: refused, never read.
            Err(_) => {
                omitted.push(path.clone());
                continue;
            }
        };
        let size = file.metadata()?.len();
        bytes = bytes.saturating_add(size);
        ensure!(bytes <= copy_limit() as u64, too_large(&copy_limit_text()));
        let destination = path
            .split('/')
            .fold(directory.path().to_path_buf(), |destination, segment| destination.join(segment));
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        write(file, size, &destination).with_context(|| format!("Cannot copy {path}"))?;
    }
    Ok(LinkFree { directory, omitted })
}

/// Writes `file`'s bytes, `size` of them when it was opened, to `destination`: on macOS a clone of it, which shares its
/// blocks until either is written, where the file system can make one.
fn write(file: File, size: u64, destination: &Path) -> Result<()> {
    if clone(&file, destination) {
        return Ok(());
    }
    let mut written = File::create(destination)?;
    // One byte past the size tells a file that grew while it was read.
    let copied = io::copy(&mut file.take(size.saturating_add(1)), &mut written)?;
    ensure!(copied <= size, "It changed while it was copied");
    Ok(())
}

/// Clones the opened `file` to `destination` where APFS can: whether it did.
#[cfg(target_vendor = "apple")]
fn clone(file: &File, destination: &Path) -> bool {
    use std::os::fd::AsRawFd;
    let Ok(destination) = std::ffi::CString::new(destination.as_os_str().as_encoded_bytes()) else {
        return false;
    };
    // SAFETY: the descriptor is open and `destination` is NUL-terminated; both outlive the call.
    unsafe { libc::fclonefileat(file.as_raw_fd(), libc::AT_FDCWD, destination.as_ptr(), 0) == 0 }
}

/// Elsewhere the copy is written.
#[cfg(not(target_vendor = "apple"))]
fn clone(_: &File, _: &Path) -> bool {
    false
}

#[cfg(test)]
mod tests;
