//! The files of a revision a violation's evidence cites: each violation's
//! `location` in a verification document ([`crate::verification::locations`]),
//! resolved against the revision the extraction was made from, so a location
//! always names a regular file of that revision, its symlinks followed.

use anyhow::Result;
use serde_json::Value;
use std::collections::VecDeque;

use super::{Runner, revision::Revision};

/// Git's mode for a symbolic link.
const SYMLINK_MODE: &str = "120000";
/// The most symlinks followed resolving one path, as a cycle's bound.
const MAX_SYMLINKS: usize = 16;
/// The longest symlink target read.
const MAX_TARGET_BYTES: usize = 4096;

/// The characters that separate a path's components: `/`, and on Windows `\\`
/// too, so a component never holds a path of its own there.
const SEPARATORS: &[char] = if cfg!(windows) { &['/', '\\'] } else { &['/'] };

impl Runner {
    /// Whether `path`, a repository-relative path with no `.` or `..`, is a
    /// symlink of `revision`: on disk for a revision there (whatever the
    /// index says of it), else by its Git mode.
    fn is_symlink(revision: &Revision, path: &str) -> bool {
        match revision.directory() {
            Some(root) => std::fs::symlink_metadata(root.join(path)).is_ok_and(|metadata| metadata.is_symlink()),
            None => revision.entries.get(path).is_some_and(|(mode, _)| mode == SYMLINK_MODE),
        }
    }

    /// What a symlink of `revision` points to, as written.
    fn link_target(&self, revision: &Revision, path: &str) -> Option<String> {
        let bytes = match revision.directory() {
            Some(root) => std::fs::read_link(root.join(path)).ok()?.to_str()?.as_bytes().to_vec(),
            None => {
                let object = revision.entries.get(path)?.1.as_deref()?;
                self.blobs(&[object], MAX_TARGET_BYTES).ok()?.pop()?
            }
        };
        String::from_utf8(bytes).ok()
    }

    /// The regular file of `revision` that `path` (relative to the
    /// repository's root, as written: `.`, `..` and symlinks anywhere in it)
    /// is, repository-relative, or none when it isn't one of the revision's
    /// files or leaves the repository. Resolved as the file system does, one
    /// component at a time: each symlink is followed before a later `..`
    /// climbs from where it led.
    pub(super) fn regular_file(&self, revision: &Revision, path: &str) -> Option<String> {
        let mut pending: VecDeque<String> = path.split(SEPARATORS).map(str::to_owned).collect();
        let mut resolved: Vec<String> = Vec::new();
        let mut followed = 0;
        while let Some(component) = pending.pop_front() {
            match component.as_str() {
                "" | "." => continue,
                ".." => {
                    resolved.pop()?;
                    continue;
                }
                // A drive or stream name on Windows.
                _ if cfg!(windows) && component.contains(':') => return None,
                _ => resolved.push(component),
            }
            let current = resolved.join("/");
            if !Self::is_symlink(revision, &current) {
                continue;
            }
            followed += 1;
            if followed > MAX_SYMLINKS {
                return None;
            }
            let target = self.link_target(revision, &current)?;
            if target.starts_with(SEPARATORS) || std::path::Path::new(&target).is_absolute() {
                return None;
            }
            // The link's target replaces it, relative to the link's directory.
            resolved.pop();
            for component in target.split(SEPARATORS).rev() {
                pending.push_front(component.to_owned());
            }
        }
        let file = resolved.join("/");
        revision.entries.contains_key(&file).then_some(file)
    }

    /// Writes each violation's location into `verification`, which judged
    /// the extraction document `document` of `revision`.
    pub(super) fn locate_in(&self, revision: &Revision, document: &Value, verification: &mut Value) {
        crate::verification::locations::add(document, verification, crate::project::prefix(), |path| {
            self.regular_file(revision, path)
        });
    }

    /// Writes each violation's location into `verification`, reading the
    /// revision the extraction document `document` records it was made from.
    pub fn locate(&self, document: &Value, verification: &mut Value) -> Result<()> {
        let revision = &document["provenance"]["revision"];
        let reference = match revision["commit"].as_str() {
            Some(commit) if revision["kind"] == "commit" => commit,
            _ => "working-tree",
        };
        let captured = self.capture(reference)?;
        self.locate_in(&captured, document, verification);
        Ok(())
    }
}
