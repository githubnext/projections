//! The files of a revision a violation's evidence cites: each violation's
//! `location` in a verification document ([`crate::verification::locations`]),
//! resolved against the revision the extraction was made from, so a location
//! always names a regular file of that revision, its symlinks followed.

use anyhow::Result;
use serde_json::Value;
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet, VecDeque};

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

/// A revision's files, as evidence paths resolve against them. It reads each
/// symlink's target once (for a revision in Git objects, all of them in one
/// batch) and resolves each path once, since many violations cite the same.
struct RevisionFiles<'a> {
    runner: &'a Runner,
    revision: &'a Revision,
    /// For a revision in Git objects: its directories, every proper prefix of a file.
    directories: OnceCell<HashSet<String>>,
    /// For a revision in Git objects: every symlink's target.
    targets: OnceCell<HashMap<String, String>>,
    resolved: HashMap<String, Option<String>>,
}

impl<'a> RevisionFiles<'a> {
    fn new(runner: &'a Runner, revision: &'a Revision) -> Self {
        Self {
            runner,
            revision,
            directories: OnceCell::new(),
            targets: OnceCell::new(),
            resolved: HashMap::new(),
        }
    }

    /// Whether `path`, a repository-relative path with no `.` or `..`, is a
    /// symlink: on disk for a revision there (whatever the index says of it),
    /// else by its Git mode.
    fn is_symlink(&self, path: &str) -> bool {
        match self.revision.directory() {
            Some(root) => std::fs::symlink_metadata(root.join(path)).is_ok_and(|metadata| metadata.is_symlink()),
            None => self.revision.entries.get(path).is_some_and(|(mode, _)| mode == SYMLINK_MODE),
        }
    }

    /// Whether `path`, as [`Self::is_symlink`] takes it, is a directory.
    fn is_directory(&self, path: &str) -> bool {
        match self.revision.directory() {
            Some(root) => std::fs::symlink_metadata(root.join(path)).is_ok_and(|metadata| metadata.is_dir()),
            None => self
                .directories
                .get_or_init(|| {
                    let files = self.revision.entries.keys();
                    files
                        .flat_map(|file| file.match_indices('/').map(|(end, _)| file[..end].to_owned()))
                        .collect()
                })
                .contains(path),
        }
    }

    /// What the symlink `path` points to, as written.
    fn link_target(&self, path: &str) -> Option<String> {
        if let Some(root) = self.revision.directory() {
            return Some(std::fs::read_link(root.join(path)).ok()?.to_str()?.to_owned());
        }
        let targets = self.targets.get_or_init(|| {
            let links: Vec<(&String, &str)> = (self.revision.entries.iter())
                .filter_map(|(file, (mode, object))| (mode == SYMLINK_MODE).then_some((file, object.as_deref()?)))
                .collect();
            let objects: Vec<&str> = links.iter().map(|(_, object)| *object).collect();
            // Links whose targets can't be read locate nothing: their violations are at their rules.
            let Ok(blobs) = self.runner.blobs(&objects, MAX_TARGET_BYTES) else {
                return HashMap::new();
            };
            (links.iter().zip(blobs))
                .filter_map(|((file, _), bytes)| Some(((*file).clone(), String::from_utf8(bytes).ok()?)))
                .collect()
        });
        targets.get(path).cloned()
    }

    /// The regular file that `path` (relative to the repository's root, as
    /// written: `.`, `..` and symlinks anywhere in it) is, repository-relative,
    /// or none when it isn't one of the revision's files or leaves the
    /// repository. Resolved as the file system does, one component at a time:
    /// each symlink is followed before a later `..` climbs from where it led,
    /// and a component with more after it must be a directory, so neither a
    /// missing directory nor a file can be climbed back out of.
    fn regular_file(&mut self, path: &str) -> Option<String> {
        if let Some(resolved) = self.resolved.get(path) {
            return resolved.clone();
        }
        let resolved = self.resolve(path);
        self.resolved.insert(path.to_owned(), resolved.clone());
        resolved
    }

    fn resolve(&self, path: &str) -> Option<String> {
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
            if self.is_symlink(&current) {
                followed += 1;
                if followed > MAX_SYMLINKS {
                    return None;
                }
                let target = self.link_target(&current)?;
                if target.starts_with(SEPARATORS) || std::path::Path::new(&target).is_absolute() {
                    return None;
                }
                // The link's target replaces it, relative to the link's directory.
                resolved.pop();
                for component in target.split(SEPARATORS).rev() {
                    pending.push_front(component.to_owned());
                }
            } else if pending.iter().any(|next| !next.is_empty() && next != ".") && !self.is_directory(&current) {
                return None;
            }
        }
        let file = resolved.join("/");
        self.revision.entries.contains_key(&file).then_some(file)
    }
}

impl Runner {
    /// Writes each violation's location into `verification`, which judged
    /// the extraction document `document` of `revision`.
    pub(super) fn locate_in(&self, revision: &Revision, document: &Value, verification: &mut Value) {
        let mut files = RevisionFiles::new(self, revision);
        crate::verification::locations::add(document, verification, crate::project::prefix(), |path| files.regular_file(path));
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
