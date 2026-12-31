//! The directories that hold the examined repository, which no program started without trust is found in: its root, its
//! checkout and, for a commit read from Git objects, its Git directory and every checkout of it.

use crate::Context;
use std::path::{Path, PathBuf};

/// The directories holding the examined repository, canonical: its root and the working checkout, where there are any
/// on disk, and, for a commit read from Git objects, its Git directory and every checkout of it; and the checkout this
/// process runs in ([`repository_directories_from`]). A program a built-in starts without trust, or one that program
/// runs by name ([`super::confine`]), is never found inside them.
pub fn repository_directories(cx: &Context) -> Vec<PathBuf> {
    repository_directories_from(cx, std::env::current_dir().ok().as_deref())
}

/// [`repository_directories`], for a process running in `here`: with the checkout `here` is in, as Git finds it
/// ([`super::enclosing_checkout`]), as the SDK finds its own Git. A commit read from Git objects may not name it, such as
/// one whose Git directory is elsewhere (`git init --separate-git-dir`); the runner starts an extractor in the
/// repository's checkout, wherever the command was run from (`-C`), so `here` is in it. Only when a `.git` is at or
/// above `here`: a directory in no checkout (the user's home, say) holds no repository, and excluding it would pass
/// over the machine's programs in it.
pub fn repository_directories_from(cx: &Context, here: Option<&Path>) -> Vec<PathBuf> {
    let repository = &cx.request()["repository"];
    let mut directories: Vec<PathBuf> = ["root", "checkout"]
        .iter()
        .filter_map(|key| repository[*key].as_str().map(PathBuf::from))
        .collect();
    // A commit read from Git objects has no root or checkout: its Git directory and its checkouts, one of which the
    // run may have started in, are the repository's.
    if let Some(git) = repository["git"]["directory"].as_str().map(Path::new) {
        directories.push(git.to_path_buf());
        directories.extend(super::checkouts(git));
    }
    if let Some(here) = here.filter(|here| in_checkout(here)) {
        directories.push(super::enclosing_checkout(here));
    }
    let mut canonical: Vec<PathBuf> = directories.iter().filter_map(|directory| directory.canonicalize().ok()).collect();
    canonical.dedup();
    canonical
}

/// Whether a `.git` of any kind is at or above `here`: whether it is in a checkout, as excluding too much is safe.
fn in_checkout(here: &Path) -> bool {
    here.ancestors()
        .any(|directory| std::fs::symlink_metadata(directory.join(".git")).is_ok())
}

/// The directories a program started without trust is never found in, nor named by a path in, for a process that runs
/// among `places` (the examined repository's directories, the revision's workspace and the directory it runs in): each
/// of them and the checkout each is in ([`super::enclosing_checkout`]), and this process's own directory with its
/// checkout ([`excluded_from`]). The SDK's runner and the CLI's keep out of the same directories.
pub fn excluded(places: &[&Path]) -> Vec<PathBuf> {
    excluded_from(places, std::env::current_dir().ok().as_deref())
}

/// [`excluded`] for a process running in `here`, which is kept out of, with its checkout, only when a `.git` is at or
/// above it: a directory in no checkout (the user's home, where the command was run from with `-C`) holds no
/// repository, and excluding it would pass over the machine's programs in it.
pub fn excluded_from(places: &[&Path], here: Option<&Path>) -> Vec<PathBuf> {
    let places: Vec<&Path> = places.iter().copied().chain(here.filter(|here| in_checkout(here))).collect();
    let checkouts: Vec<PathBuf> = places.iter().map(|place| super::enclosing_checkout(place)).collect();
    places.into_iter().map(Path::to_path_buf).chain(checkouts).collect()
}
