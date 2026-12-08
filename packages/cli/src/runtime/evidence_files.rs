//! The files of a revision a violation's evidence cites: each violation's
//! `location` in a verification document ([`crate::verification::locations`]),
//! resolved against the revision the extraction was made from, so a location
//! always names a regular file of that revision, its symlinks followed.

use anyhow::Result;
use serde_json::Value;

use super::{Runner, revision::Revision};

/// Git's mode for a symbolic link.
const SYMLINK_MODE: &str = "120000";
/// The most symlinks followed resolving one path, as a cycle's bound.
const MAX_SYMLINKS: usize = 16;
/// The longest symlink target read.
const MAX_TARGET_BYTES: usize = 4096;

/// `path`'s directory, repository-relative; empty at the root.
fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(directory, _)| directory)
}

impl Runner {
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

    /// The regular file of `revision` that `path` (repository-relative) is,
    /// once the symlinks it is or passes through are followed, or none when
    /// it isn't one or a link leaves the repository.
    pub(super) fn regular_file(&self, revision: &Revision, path: &str) -> Option<String> {
        let mut path = path.to_owned();
        for _ in 0..MAX_SYMLINKS {
            let (link, rest) = match revision.entries.get(&path) {
                Some((mode, _)) if mode != SYMLINK_MODE => return Some(path),
                Some(_) => (path.clone(), String::new()),
                // A symlinked directory on the way: Git lists the link, not what is beneath it.
                None => {
                    let link = path
                        .match_indices('/')
                        .map(|(end, _)| &path[..end])
                        .find(|ancestor| revision.entries.get(*ancestor).is_some_and(|(mode, _)| mode == SYMLINK_MODE))?;
                    (link.to_owned(), path[link.len() + 1..].to_owned())
                }
            };
            let target = self.link_target(revision, &link)?;
            let resolved = projections_extractor_sdk::project_path(parent(&link), &target).ok()?;
            path = projections_extractor_sdk::project_path(&resolved, &rest).ok()?;
        }
        None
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
