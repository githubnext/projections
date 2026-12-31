//! `projections doctor`'s check of `PATH` for links into the repository: a program Projections starts without
//! `--trust` never searches the repository, but it can still run, by name, a link to the repository's code that the
//! user put in a directory on `PATH` outside it (`npm link`'s, or one made by hand). That is the user's own setup, so
//! a run never looks for one; doctor says where they are.

use super::item;
use projections_extractor_sdk::programs::links_into;
use serde_json::Value;
use std::ffi::OsStr;
use std::path::Path;

/// A warning naming each link into the repository at `root` (any checkout of it) in a directory of this process's
/// `PATH` that a program started without trust may search; nothing when there's none.
pub(super) fn item_for(root: &Path) -> Option<Value> {
    item_on(root, &std::env::var_os("PATH").unwrap_or_default())
}

/// [`item_for`] with the search path `path`.
fn item_on(root: &Path, path: &OsStr) -> Option<Value> {
    let links = links_into(path, &[root], cfg!(windows));
    if links.is_empty() {
        return None;
    }
    let listed: Vec<String> = links
        .iter()
        .map(|(link, target)| format!("{} (to {})", link.display(), target.display()))
        .collect();
    Some(item(
        "warn",
        "PATH",
        format!(
            "{} on PATH outside the repository link into it: a program Projections starts without --trust can still run \
             one by name, which runs the repository's code. They're your own setup (npm link, or a link you made); remove \
             any you don't mean to run: {}",
            if links.len() == 1 { "A file" } else { "Files" },
            listed.join(", ")
        ),
    ))
}

#[cfg(all(test, unix))]
mod tests {
    use super::item_on;

    #[test]
    fn a_link_into_the_checkout_is_warned_of() {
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
        assert_eq!(item_on(&root, path), None);
        std::os::unix::fs::symlink(root.join("bin").join("tool"), machine.join("tool")).unwrap();
        let warned = item_on(&root, path).unwrap();
        assert_eq!(warned["status"], "warn");
        let message = warned["message"].as_str().unwrap();
        assert!(message.contains(&machine.join("tool").display().to_string()), "{message}");
        assert!(!message.contains("ordinary"), "{message}");
    }
}
