//! `projections doctor`'s check of `PATH` for links into the repository: a program Projections starts without
//! `--trust` never searches the repository, but it can still run, by name, a link to the repository's code that the
//! user put in a directory on `PATH` outside it (`npm link`'s, or one made by hand). That is the user's own setup, so
//! a run never looks for one; doctor says where they are.

use super::item;
use projections_extractor_sdk::programs::{Held, links_into};
use serde_json::Value;
use std::ffi::OsStr;
use std::path::Path;

/// A warning naming each link into the repository at `root` (any checkout of it) in a directory of this process's
/// `PATH` that a program started without trust may search, and another naming each whose target can't be shown to be
/// outside it; nothing when there's none.
pub(super) fn items(root: &Path) -> Vec<Value> {
    items_on(root, &std::env::var_os("PATH").unwrap_or_default())
}

/// [`items`] with the search path `path`.
fn items_on(root: &Path, path: &OsStr) -> Vec<Value> {
    let links = links_into(path, &[root], cfg!(windows));
    let listed = |held: Held| -> Vec<String> {
        links
            .iter()
            .filter(|(_, _, why)| *why == held)
            .map(|(link, target, _)| format!("{} (to {})", link.display(), target.display()))
            .collect()
    };
    let (inside, unplaced) = (listed(Held::Inside), listed(Held::Unplaced));
    let mut items = Vec::new();
    if !inside.is_empty() {
        items.push(item(
            "warn",
            "PATH",
            format!(
                "These files on PATH outside the repository link into it: a program Projections starts without --trust can \
                 still run each by name, which runs the repository's code. They're your own setup (npm link, or a link you \
                 made); remove any you don't mean to run: {}",
                inside.join(", ")
            ),
        ));
    }
    if !unplaced.is_empty() {
        items.push(item(
            "warn",
            "PATH",
            format!(
                "These links on PATH outside the repository can't be shown to lead outside it: a `.git` above where each \
                 leads names a Git directory that can't be found, so Projections never searches there without --trust, \
                 but a program it starts can still run each by name. Check where each leads, and remove any you don't \
                 mean to run: {}",
                unplaced.join(", ")
            ),
        ));
    }
    items
}

#[cfg(all(test, unix))]
mod tests {
    use super::items_on;

    #[test]
    fn a_link_into_the_checkout_and_one_that_cant_be_placed_are_warned_of_apart() {
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path().canonicalize().unwrap();
        let (root, machine) = (base.join("repository"), base.join("machine"));
        for directory in [
            root.join(".git").join("objects"),
            root.join(".git").join("refs"),
            root.join("bin"),
            machine.clone(),
        ] {
            std::fs::create_dir_all(directory).unwrap();
        }
        std::fs::write(root.join(".git").join("HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(root.join("bin").join("tool"), "").unwrap();
        std::fs::write(machine.join("ordinary"), "").unwrap();
        let path = machine.as_os_str();
        assert_eq!(items_on(&root, path), Vec::<serde_json::Value>::new());
        // Into the repository, and into a checkout whose `.git` names a Git directory that can't be placed.
        std::os::unix::fs::symlink(root.join("bin").join("tool"), machine.join("tool")).unwrap();
        let stray = base.join("stray");
        std::fs::create_dir_all(stray.join("bin")).unwrap();
        std::fs::write(stray.join(".git"), "gitdir: missing/../elsewhere\n").unwrap();
        std::fs::write(stray.join("bin").join("other"), "").unwrap();
        std::os::unix::fs::symlink(stray.join("bin").join("other"), machine.join("other")).unwrap();
        let warned = items_on(&root, path);
        let messages: Vec<&str> = warned.iter().map(|item| item["message"].as_str().unwrap()).collect();
        assert!(warned.iter().all(|item| item["status"] == "warn"), "{warned:?}");
        assert_eq!(messages.len(), 2, "{messages:?}");
        assert!(
            messages[0].starts_with("These files on PATH outside the repository link into it"),
            "{}",
            messages[0]
        );
        assert!(messages[0].contains(&machine.join("tool").display().to_string()), "{}", messages[0]);
        assert!(
            !messages[0].contains("other") && !messages[0].contains("ordinary"),
            "{}",
            messages[0]
        );
        assert!(messages[1].contains("can't be shown to lead outside it"), "{}", messages[1]);
        assert!(
            messages[1].contains(&machine.join("other").display().to_string()),
            "{}",
            messages[1]
        );
        assert!(
            !messages[1].contains(&machine.join("tool").display().to_string()),
            "{}",
            messages[1]
        );
    }
}
