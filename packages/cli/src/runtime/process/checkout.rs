//! Where the checkout a directory is in begins, as Git finds it, before Git is asked: what the runner's first Git lookup
//! keeps out of.

use std::path::{Path, PathBuf};

/// The nearest directory at or above `path` whose `.git` Git would take for a checkout's, as Git finds the checkout;
/// `path` itself when there is none.
pub(in crate::runtime) fn enclosing_checkout(path: &Path) -> PathBuf {
    let start = projections_extractor_sdk::canonical(path).unwrap_or_else(|_| path.to_path_buf());
    start
        .ancestors()
        .find(|directory| git_directory(&directory.join(".git")))
        .map_or_else(|| path.to_path_buf(), Path::to_path_buf)
}

/// Whether Git takes `dot_git` for a checkout's: a `.git` file (a worktree's, a submodule's), or a directory holding a
/// valid `HEAD` and, in it or in the directory its `commondir` names, `objects` and `refs`, as Git's own
/// `is_git_directory` asks, either reached through a link too, as Git follows one. Git passes over any other, an empty
/// one too, and looks further up.
fn git_directory(dot_git: &Path) -> bool {
    match std::fs::metadata(dot_git) {
        Ok(metadata) if metadata.is_dir() => {
            let common = common_directory(dot_git);
            valid_head(&dot_git.join("HEAD")) && common.join("objects").is_dir() && common.join("refs").is_dir()
        }
        Ok(metadata) => metadata.is_file(),
        Err(_) => false,
    }
}

/// The directory holding `dot_git`'s objects and refs: the one its `commondir` names, relative to it unless absolute, or
/// `dot_git` itself.
fn common_directory(dot_git: &Path) -> PathBuf {
    match std::fs::read_to_string(dot_git.join("commondir")) {
        Ok(text) => dot_git.join(text.trim_end_matches(['\n', '\r'])),
        Err(_) => dot_git.to_path_buf(),
    }
}

/// Whether `head` is a `HEAD` Git takes, as its `validate_headref` asks: a link into `refs/`, `ref: refs/…`, or an object
/// ID (40 or 64 hexadecimal digits).
fn valid_head(head: &Path) -> bool {
    if let Ok(target) = std::fs::read_link(head) {
        return target.starts_with("refs");
    }
    let Ok(text) = std::fs::read_to_string(head) else {
        return false;
    };
    let text = text.trim_end();
    match text.strip_prefix("ref:") {
        Some(reference) => reference.trim_start().starts_with("refs/"),
        None => matches!(text.len(), 40 | 64) && text.bytes().all(|byte| byte.is_ascii_hexdigit()),
    }
}

#[cfg(test)]
#[path = "checkout_tests.rs"]
mod tests;
