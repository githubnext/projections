//! What a program found with directories excluded ([`super::search`]) is kept out of: the directories excluded, every
//! place their repositories hold code in as Git records it, and any checkout whose own `.git` leads into one of those
//! repositories.

#[allow(deprecated)]
use super::{checkouts, common_directory, git_directory_of, gitfile_target, within};
use std::path::{Path, PathBuf};

/// What a program found with directories excluded is kept out of ([`roots`]).
pub(super) struct Roots {
    /// Each excluded directory and its repository's other places, as named and with their links resolved.
    places: Vec<PathBuf>,
    /// The common Git directory of each excluded one's repository, as named and with its links resolved: a checkout whose
    /// `.git` leads into one is that repository's, whether or not its Git directory records it ([`Roots::checkout_held`]).
    commons: Vec<PathBuf>,
}

/// Why a path is the repository's, as [`super::links_into`] reports it.
#[deprecated(
    note = "Every run is trusted, so nothing keeps programs out of the repository any more (deprecations: rust-sdk-program-exclusions)"
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Held {
    /// It is in the repository, or a checkout of it: one excluded, one its Git directory records, or one whose `.git`
    /// leads into its Git directory.
    Inside,
    /// It can't be shown to be outside: a `.git` above it names a Git directory that can't be placed (links that go
    /// round, a `..` after what doesn't exist), so it is kept out as though it were the repository's.
    Unplaced,
}

#[allow(deprecated)]
impl Roots {
    /// Whether `path` is in one of the places, or in a checkout of an excluded one's repository, or can't be shown not to
    /// be ([`Roots::held`]), on `windows` without regard to case.
    pub(super) fn hold(&self, path: &Path, windows: bool) -> bool {
        self.held(path, windows).is_some()
    }

    /// Why `path` is held ([`Roots::hold`]), if it is: [`Held::Inside`] when it is in one of the places or a checkout of
    /// an excluded one's repository, else [`Held::Unplaced`] when a `.git` above it can't be placed.
    pub(super) fn held(&self, path: &Path, windows: bool) -> Option<Held> {
        if self.places.iter().any(|root| within(path, root, windows)) {
            return Some(Held::Inside);
        }
        self.checkout_held(path, windows)
    }

    /// Whether a directory at or above `path` has a `.git` (a directory, a file naming one, or a link to either,
    /// dangling too) that leads into one of [`Roots::commons`]: its Git directory, as named or as its links lead, is in
    /// one (the common directory itself, or a worktree's own under its `worktrees`, recorded there or not), or names
    /// one as its common directory, as named or as followed ([`Held::Inside`]); or, failing that, one whose Git
    /// directory, or the common directory it names, can't be placed ([`Held::Unplaced`]). Every such directory is
    /// asked, not only the nearest, so a checkout of another repository inside a missed one doesn't hide it. This finds
    /// a checkout of the repository that nothing under its Git directory names, such as a main checkout whose `.git`
    /// links to metadata elsewhere, examined from a linked worktree, or one only Git's own reading of its config names.
    fn checkout_held(&self, path: &Path, windows: bool) -> Option<Held> {
        if self.commons.is_empty() {
            return None;
        }
        let leads_in = |git: &Path| self.commons.iter().any(|common| within(git, common, windows));
        let mut unplaced = false;
        for directory in path.ancestors() {
            let Some(git) = git_directory_named(directory) else {
                continue;
            };
            // As named and as followed both, and one that can't be placed (links that go round, a `..` after what
            // doesn't exist) is held: excluding too much is safe, and too little isn't.
            let followed = resolved_where_it_exists(&git);
            // Its common directory too, read from its `commondir`, the same two ways.
            let common = common_directory(&git);
            let common_followed = resolved_where_it_exists(&common);
            if leads_in(&git)
                || followed.as_deref().is_some_and(leads_in)
                || leads_in(&common)
                || common_followed.as_deref().is_some_and(leads_in)
            {
                return Some(Held::Inside);
            }
            unplaced |= followed.is_none() || common_followed.is_none();
        }
        unplaced.then_some(Held::Unplaced)
    }
}

/// The Git directory the `.git` in `directory` names, if it has one: itself when it is a directory, the one a `gitdir:`
/// file names, or where a dangling link points (a pruned worktree's Git directory, say).
fn git_directory_named(directory: &Path) -> Option<PathBuf> {
    let dot_git = directory.join(".git");
    match std::fs::metadata(&dot_git) {
        Ok(metadata) if metadata.is_dir() => Some(dot_git),
        Ok(metadata) if metadata.is_file() => gitfile_target(&dot_git),
        Err(_) => std::fs::read_link(&dot_git).ok().map(|target| directory.join(target)),
        _ => None,
    }
}

/// How many dangling links [`resolved_where_it_exists`] follows before it gives up, as Linux's own path lookup does
/// (`MAXSYMLINKS`): a cycle of links places nothing.
const LINK_HOPS: usize = 40;

/// `path` with the links (and `..`) of the part of it that exists resolved, and the rest, which doesn't, as named: a
/// worktree's own Git directory that was pruned is still under the common directory it was in, and a dangling link's
/// target is where it would be. A dangling link on the way is followed to where it points, up to [`LINK_HOPS`] of them.
/// `None` when nothing of it resolves, the links go round, or the part that doesn't exist steps up (`..`) or names the
/// current directory (`.`), which only the file system could place.
pub(super) fn resolved_where_it_exists(path: &Path) -> Option<PathBuf> {
    let mut path = path.to_path_buf();
    for _ in 0..=LINK_HOPS {
        match placed(&path)? {
            Placed::Resolved(resolved) => return Some(resolved),
            Placed::Through(followed) => path = followed,
        }
    }
    None
}

/// Where [`placed`] puts a path.
enum Placed {
    /// With what exists of it resolved and the rest as named.
    Resolved(PathBuf),
    /// Through a dangling link on the way: where it points, with the rest of the path after it.
    Through(PathBuf),
}

/// The nearest part of `path` that resolves, with the rest joined as named ([`Placed::Resolved`]), or the first dangling
/// link found on the way up, followed ([`Placed::Through`]). `None` when the rest steps up (`..`) or names `.`.
fn placed(path: &Path) -> Option<Placed> {
    let mut missing = Vec::new();
    for ancestor in path.ancestors() {
        let rest = |start: PathBuf| missing.iter().rev().fold(start, |path: PathBuf, name| path.join(name));
        if let Ok(resolved) = ancestor.canonicalize() {
            return Some(Placed::Resolved(rest(resolved)));
        }
        if let (Ok(target), Some(parent)) = (std::fs::read_link(ancestor), ancestor.parent()) {
            return Some(Placed::Through(rest(parent.join(target))));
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
/// directory ([`Roots::commons`]); `None` when one of `excluded` can't be resolved, or has a `.git` that isn't a Git
/// directory Git would take, so nothing is found rather than something in it.
pub(super) fn roots(excluded: &[&Path]) -> Option<Roots> {
    let mut roots = Roots {
        places: Vec::new(),
        commons: Vec::new(),
    };
    for root in excluded {
        roots.places.push(root.to_path_buf());
        roots.places.push(root.canonicalize().ok()?);
        let Some(git) = git_directory_of(root) else {
            // A `.git` Git wouldn't take (one whose `commondir` or `HEAD` isn't a file, say) names no repository whose
            // other places could be kept out: nothing is found.
            if std::fs::symlink_metadata(root.join(".git")).is_ok() {
                return None;
            }
            continue;
        };
        let common = common_directory(&git);
        roots.commons.extend(common.canonicalize().ok());
        roots.commons.push(common.clone());
        for place in repository_places(&git, common) {
            // One Git records that is gone (a removed worktree) is kept out as named.
            roots.places.extend(place.canonicalize().ok());
            roots.places.push(place);
        }
    }
    Some(roots)
}

/// The places the repository whose Git directory is `git`, and common Git directory `common`, holds its code in, as Git
/// records them: that directory and every checkout of it ([`checkouts`]: the main one, each linked worktree, a
/// submodule's own, and those `git`'s own configs name, though `git` isn't one its common directory's `worktrees`
/// records), so a sibling worktree is the repository's as much as the excluded one is.
#[allow(deprecated)]
fn repository_places(git: &Path, common: PathBuf) -> Vec<PathBuf> {
    // As named and resolved both: a `.git` that links to metadata elsewhere names the checkout it is in, and the one
    // its metadata is in is the repository's too.
    let mut places = checkouts(git);
    if let Ok(resolved) = common.canonicalize() {
        places.extend(checkouts(&resolved));
        places.push(resolved);
    }
    places.push(common);
    places
}

#[cfg(test)]
#[path = "roots_tests.rs"]
mod tests;
