//! How a Git directory's checkouts are read.

use super::{checkouts, config_value};
use std::fs;

#[test]
fn a_git_directorys_checkouts_are_its_superprojects_its_core_worktree_and_its_linked_worktrees() {
    let scratch = tempfile::tempdir().unwrap();
    let parent = scratch.path().join("parent");
    // A submodule's Git directory, in its superproject's .git, names its own checkout as core.worktree.
    let module = parent.join(".git").join("modules").join("child");
    fs::create_dir_all(&module).unwrap();
    fs::write(
        module.join("config"),
        "[core] # checkout settings\n\tbare = false\n\tworktree = ../../../child\n",
    )
    .unwrap();
    // A linked worktree, whose path Git writes as it is, any bytes on Unix.
    let linked = module.join("worktrees").join("linked");
    fs::create_dir_all(&linked).unwrap();
    #[cfg(unix)]
    let elsewhere = {
        use std::os::unix::ffi::OsStrExt;
        scratch.path().join(std::ffi::OsStr::from_bytes(b"else\xffwhere"))
    };
    #[cfg(not(unix))]
    let elsewhere = scratch.path().join("elsewhere");
    let mut named = elsewhere.join(".git").into_os_string();
    named.push("\n");
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        fs::write(linked.join("gitdir"), named.as_bytes()).unwrap();
    }
    #[cfg(not(unix))]
    fs::write(linked.join("gitdir"), named.to_string_lossy().as_bytes()).unwrap();
    let found = checkouts(&module);
    assert_eq!(
        found,
        [parent.clone(), module.join("..").join("..").join("..").join("child"), elsewhere]
    );
}

#[test]
fn a_config_value_is_read_as_git_reads_it() {
    for (raw, read) in [
        (r#"../../../child"#, "../../../child"),
        (r#""../project #one""#, "../project #one"),
        (r#"../a\"b\\c ; comment"#, "../a\"b\\c"),
        (r#"  "../spaced  " # comment"#, "../spaced  "),
        (r#"../tab\there"#, "../tab\there"),
    ] {
        assert_eq!(config_value(raw.as_bytes()), read.as_bytes(), "{raw}");
    }
}

#[test]
fn a_worktrees_own_git_directory_has_every_checkout_of_its_repository() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (main, one, two) = crate::programs::tests::linked_worktrees(&base);
    let own = main.join(".git").join("worktrees").join("one");
    let found = checkouts(&own);
    for checkout in [&main, &one, &two] {
        assert!(found.contains(checkout), "{} not in {found:?}", checkout.display());
    }
    // A bare repository's worktree's too: its sibling.
    let (bare, one, two) = crate::programs::tests::bare_with_worktrees(&base.join("bare"));
    let found = checkouts(&bare.join("worktrees").join("one"));
    for checkout in [&one, &two] {
        assert!(found.contains(checkout), "{} not in {found:?}", checkout.display());
    }
}
