//! The links into the repository on a search path: what `projections doctor` warns of. A program started without trust
//! searches only directories outside the repository ([`super::kept_directories`]), but one of those may hold a link the
//! user made into it (`npm link`'s, or one made by hand), and a program run by that name runs the repository's code. That
//! is the user's own setup, as an editable install (`pip install -e`) or a program built from the repository and
//! installed (`cargo install --path`) is, so a run doesn't look for one: doctor lists them, once, when asked.

use super::kept_directories;
use super::roots::{Held, resolved_where_it_exists, roots};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Each link in a directory of the search path `path` that a program started without trust may search
/// ([`super::kept_directories`]) whose target is inside one of `excluded` or a checkout of their repositories, or can't
/// be shown to be outside them, with the target and which ([`Held`]): as it resolves (for one that doesn't, as far as
/// the path it names resolves, its links and `..`, the rest as named), or else as the link names it, one shown to be
/// inside first. A link to a directory isn't one, as it runs nothing; nor is one that names
/// nothing to read, such as a Windows app execution alias, nor a file that isn't a link, which no search path lookup
/// can tell from any other installed program.
pub fn links_into(path: &OsStr, excluded: &[&Path], windows: bool) -> Vec<(PathBuf, PathBuf, Held)> {
    let Some(roots) = roots(excluded) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for directory in kept_directories(path, excluded, windows) {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            if !entry.file_type().is_ok_and(|kind| kind.is_symlink()) {
                continue;
            }
            let link = entry.path();
            // As it resolves, and as the link names it: a target named in the repository is one, wherever it leads.
            let named = std::fs::read_link(&link).ok().map(|named| directory.join(named));
            let followed = link.canonicalize().ok().or_else(|| resolved_where_it_exists(named.as_deref()?));
            let held: Vec<(PathBuf, Held)> = [followed, named]
                .into_iter()
                .flatten()
                .filter(|target| !target.is_dir())
                .filter_map(|target| roots.held(&target, windows).map(|held| (target, held)))
                .collect();
            // One shown to be inside it over one that can't be shown to be outside.
            let shown = held.iter().find(|(_, held)| *held == Held::Inside).or(held.first());
            if let Some((target, held)) = shown {
                found.push((link, target.clone(), *held));
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

#[cfg(test)]
#[path = "links_tests.rs"]
mod tests;
