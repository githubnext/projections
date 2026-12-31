//! What a program found without trust is kept out of: the directories excluded, every place their repositories hold code
//! in as Git records it, and any checkout whose own `.git` leads into one of those repositories.

use super::{checkouts, common_directory, git_directory_of, gitfile_target, within};
use std::path::{Path, PathBuf};

/// What a program found without trust is kept out of ([`roots`]).
pub(super) struct Roots {
    /// Each excluded directory and its repository's other places, as named and with their links resolved.
    places: Vec<PathBuf>,
    /// The common Git directory of each excluded one's repository, with its links resolved: a checkout whose `.git` leads
    /// into one is that repository's, whether or not its Git directory records it ([`Roots::checkout_holds`]).
    commons: Vec<PathBuf>,
}

impl Roots {
    /// Whether `path` is in one of the places, or in a checkout of an excluded one's repository ([`Roots::checkout_holds`]),
    /// on `windows` without regard to case.
    pub(super) fn hold(&self, path: &Path, windows: bool) -> bool {
        self.places.iter().any(|root| within(path, root, windows)) || self.checkout_holds(path, windows)
    }

    /// Whether a directory at or above `path` has a `.git` (a directory, a file naming one, or a link to either, dangling
    /// too) that leads into one of [`Roots::commons`]: its Git directory is in one (the common directory itself, or a
    /// worktree's own under its `worktrees`, recorded there or not), or names one as its common directory. Every such directory is
    /// asked, not only the nearest, so a checkout of another repository inside a missed one doesn't hide it. This finds
    /// a checkout of the repository that nothing under its Git directory names, such as a main checkout whose `.git`
    /// links to metadata elsewhere, examined from a linked worktree, or one only Git's own reading of its config names.
    fn checkout_holds(&self, path: &Path, windows: bool) -> bool {
        if self.commons.is_empty() {
            return false;
        }
        let leads_in = |git: &Path| self.commons.iter().any(|common| within(git, common, windows));
        path.ancestors().any(|directory| {
            let dot_git = directory.join(".git");
            let git = match std::fs::metadata(&dot_git) {
                Ok(metadata) if metadata.is_dir() => dot_git,
                Ok(metadata) if metadata.is_file() => match gitfile_target(&dot_git) {
                    Some(target) => target,
                    None => return false,
                },
                // A link to a Git directory that is gone, such as a pruned worktree's: where it points.
                Err(_) => match std::fs::read_link(&dot_git) {
                    Ok(target) => directory.join(target),
                    Err(_) => return false,
                },
                _ => return false,
            };
            resolved_where_it_exists(&git).is_some_and(|git| leads_in(&git))
                || common_directory(&git).canonicalize().is_ok_and(|common| leads_in(&common))
        })
    }
}

/// `path` with the links (and `..`) of the part of it that exists resolved, and the rest, which doesn't, as named: a
/// worktree's own Git directory that was pruned is still under the common directory it was in, and a dangling link's
/// target is where it would be. `None` when nothing of it resolves, or the part that doesn't exist steps up (`..`) or
/// names the current directory (`.`), which only the file system could place.
pub(super) fn resolved_where_it_exists(path: &Path) -> Option<PathBuf> {
    let mut missing = Vec::new();
    for ancestor in path.ancestors() {
        if let Ok(resolved) = ancestor.canonicalize() {
            return Some(missing.iter().rev().fold(resolved, |resolved, name| resolved.join(name)));
        }
        match ancestor.components().next_back() {
            Some(std::path::Component::Normal(name)) => missing.push(name),
            _ => return None,
        }
    }
    None
}

/// Each of `excluded` as given and with its links resolved, so a path is matched however it's named, and for one at the
/// top of a checkout or a Git directory, its repository's other places ([`repository_places`]) and its common Git
/// directory ([`Roots::commons`]); `None` when one of `excluded` can't be resolved, so nothing is found rather than
/// something in it.
pub(super) fn roots(excluded: &[&Path]) -> Option<Roots> {
    let mut roots = Roots {
        places: Vec::new(),
        commons: Vec::new(),
    };
    for root in excluded {
        roots.places.push(root.to_path_buf());
        roots.places.push(root.canonicalize().ok()?);
        let Some(git) = git_directory_of(root) else {
            continue;
        };
        let common = common_directory(&git);
        roots.commons.extend(common.canonicalize().ok());
        for place in repository_places(common) {
            // One Git records that is gone (a removed worktree) is kept out as named.
            roots.places.extend(place.canonicalize().ok());
            roots.places.push(place);
        }
    }
    Some(roots)
}

/// The places the repository whose common Git directory is `common` holds its code in, as Git records them: that
/// directory and every checkout of it ([`checkouts`]: the main one, each linked worktree, a submodule's own), so a
/// sibling worktree is the repository's as much as the excluded one is.
fn repository_places(common: PathBuf) -> Vec<PathBuf> {
    // As named and resolved both: a `.git` that links to metadata elsewhere names the checkout it is in, and the one
    // its metadata is in is the repository's too.
    let mut places = checkouts(&common);
    if let Ok(resolved) = common.canonicalize() {
        places.extend(checkouts(&resolved));
        places.push(resolved);
    }
    places.push(common);
    places
}
