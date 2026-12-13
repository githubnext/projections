//! Where the checkout stands, and the pair candidates that follow from it.

use super::{
    WORKING_TREE,
    constants::{PATH_PREFIXED_TAG, PRODUCT_RELEASE_TAG},
};
use crate::runtime::Runner;
use serde_json::{Value, json};
use std::path::Path;

/// The most `git status` output read, in bytes.
pub(crate) const STATUS_LIMIT: usize = 16 * 1024 * 1024;

/// Prefer the product's bare version tags over path-prefixed module tags.
fn describe_tag(runner: &Runner, root: &Path, reference: &str, exact: bool, product: bool) -> Option<String> {
    let mut args = vec!["describe", "--tags"];
    if exact {
        args.push("--exact-match");
    } else {
        args.push("--abbrev=0");
    }
    if product {
        args.extend(["--match", PRODUCT_RELEASE_TAG, "--exclude", PATH_PREFIXED_TAG]);
    }
    args.extend(["--end-of-options", reference]);
    runner.git_text(root, &args).ok().map(|tag| tag.trim().to_owned())
}

/// One `git status --porcelain=v1 -z` entry: its two-letter code and repository-relative path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StatusEntry {
    pub code: String,
    pub path: String,
}

/// Parses `git status --porcelain=v1 -z` output; a rename's or copy's original path is skipped.
pub(crate) fn status_entries(text: &str) -> Vec<StatusEntry> {
    let mut entries = Vec::new();
    let mut fields = text.split('\0');
    while let Some(field) = fields.next() {
        let (Some(code), Some(path)) = (field.get(..2), field.get(3..)) else {
            continue;
        };
        if path.is_empty() {
            continue;
        }
        // Either column can be a rename or copy: the index's, or the working tree's for an intent-to-add file.
        if code.contains(['R', 'C']) {
            fields.next();
        }
        entries.push(StatusEntry {
            code: code.to_owned(),
            path: path.to_owned(),
        });
    }
    entries
}

/// Where the checkout stands: its `HEAD`, whether the working tree has
/// changes, its branch, and the default branch it diverged from.
pub(crate) struct State {
    pub head: Option<String>,
    pub dirty: bool,
    /// The working tree's uncommitted files: changed (tracked) and untracked.
    pub changed: u64,
    pub untracked: u64,
    pub branch: Option<String>,
    pub default_branch: Option<String>,
    pub merge_base: Option<String>,
}

impl State {
    pub fn read(runner: &Runner, root: &Path) -> Self {
        let head = runner.resolve(root, "HEAD").ok();
        // A status Git can't give (a bare repository) is a clean one: there is no working tree to change.
        let entries = match runner.git(
            root,
            &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
            None,
            STATUS_LIMIT,
        ) {
            Ok(status) => status_entries(&String::from_utf8_lossy(&status)),
            Err(_) => Vec::new(),
        };
        let untracked = entries.iter().filter(|entry| entry.code == "??").count() as u64;
        let changed = entries.len() as u64 - untracked;
        let dirty = !entries.is_empty();
        let branch = runner
            .git_text(root, &["symbolic-ref", "--quiet", "--short", "HEAD"])
            .ok()
            .map(|name| name.trim().to_owned());
        let default_branch = super::default_branch(runner, root);
        let merge_base = match (&branch, &default_branch, &head) {
            (Some(branch), Some(default), Some(_)) if branch != default => runner
                .git_text(root, &["merge-base", "HEAD", default])
                .ok()
                .map(|commit| commit.trim().to_owned()),
            _ => None,
        };
        Self {
            head,
            dirty,
            changed,
            untracked,
            branch,
            default_branch,
            merge_base,
        }
    }

    /// Candidates, in the order the default is chosen from.
    pub fn candidates(&self, runner: &Runner, root: &Path, bookmarks: &[Value], projection: Option<&str>) -> Vec<Value> {
        let mut candidates: Vec<Value> = Vec::new();
        for bookmark in bookmarks {
            if projection.is_some_and(|id| bookmark["projectionId"] != id) {
                continue;
            }
            candidates.push(json!({
                "before": bookmark["before"], "after": bookmark["after"],
                "label": bookmark["title"], "source": "bookmark", "bookmark": bookmark["id"],
            }));
        }
        if let (Some(base), Some(branch), Some(default)) = (&self.merge_base, &self.branch, &self.default_branch) {
            candidates.push(json!({
                "before": base, "after": WORKING_TREE,
                "label": format!("{branch} since {default}"), "source": "merge-base",
            }));
        }
        if self.head.is_some() {
            self.head_candidates(runner, root, &mut candidates);
        }
        candidates
    }

    /// The candidates around `HEAD`: since the nearest tag, its parent, and
    /// uncommitted changes.
    fn head_candidates(&self, runner: &Runner, root: &Path, candidates: &mut Vec<Value>) {
        let dirty = self.dirty;
        // Stay in the product release series when it exists; otherwise keep supporting any tag.
        let product = describe_tag(runner, root, "HEAD^", false, true);
        let previous = product.clone().or_else(|| describe_tag(runner, root, "HEAD^", false, false));
        if let Some(previous) = previous {
            let at_head = describe_tag(runner, root, "HEAD", true, true).or_else(|| {
                if product.is_none() {
                    describe_tag(runner, root, "HEAD", true, false)
                } else {
                    None
                }
            });
            let after = at_head.unwrap_or_else(|| "HEAD".to_owned());
            if previous != after {
                candidates.push(json!({
                    "before": previous, "after": after,
                    "label": format!("{previous} → {after}"), "source": "tag",
                }));
            }
        }
        if runner.resolve(root, "HEAD~1").is_ok() {
            candidates.push(json!({"before": "HEAD~1", "after": "HEAD", "label": "HEAD~1 → HEAD", "source": "parent"}));
        }
        if dirty {
            candidates.push(json!({
                "before": "HEAD", "after": WORKING_TREE,
                "label": "Your uncommitted changes", "source": "working-tree",
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::status_entries;

    #[test]
    fn a_rename_in_either_column_skips_its_original_path() {
        // ` R`: a rename Git sees in the working tree, as for a renamed intent-to-add file.
        let entries = status_entries("R  moved.txt\0was.txt\0 R new.txt\0old.txt\0 M other.txt\0");
        let paths: Vec<_> = entries.iter().map(|entry| entry.path.as_str()).collect();
        assert_eq!(paths, ["moved.txt", "new.txt", "other.txt"]);
    }

    #[test]
    fn a_field_that_isnt_an_entry_is_skipped_without_panicking() {
        assert!(status_entries("€€\0é\0").is_empty());
    }
}
