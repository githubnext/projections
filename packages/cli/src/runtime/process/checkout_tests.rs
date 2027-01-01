//! Where the runner takes a checkout's root to be before Git says.

use std::fs;
use std::path::Path;

/// A `.git` directory Git takes for a checkout's: one holding `HEAD`, `objects` and `refs`.
fn git_directory_in(directory: &Path) {
    let dot_git = directory.join(".git");
    fs::create_dir_all(dot_git.join("objects")).unwrap();
    fs::create_dir_all(dot_git.join("refs")).unwrap();
    fs::write(dot_git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
}

#[cfg(unix)]
#[test]
fn when_git_cant_say_the_root_the_enclosing_checkout_is_it() {
    let scratch = tempfile::tempdir().unwrap();
    let base = projections_extractor_sdk::canonical(scratch.path()).unwrap();
    let root = base.join("checkout");
    git_directory_in(&root);
    // A start Git can't look from (it doesn't exist), below the checkout: the checkout stands for its root.
    let runner = crate::runtime::Runner::at_checkout(root.join("missing").join("sub"));
    assert_eq!(runner.repo, root);
    // With no `.git` above at all, the root stays where it started.
    let alone = base.join("alone").join("missing");
    assert_eq!(crate::runtime::Runner::at_checkout(alone.clone()).repo, alone);
}
