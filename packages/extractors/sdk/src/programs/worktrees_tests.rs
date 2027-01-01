//! How a Git directory's checkouts are read.

#![allow(deprecated)]

use super::{checkouts, config_value, core_worktrees};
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
        assert_eq!(config_value(raw.as_bytes()).0, read.as_bytes(), "{raw}");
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

#[test]
fn every_core_worktree_is_a_checkout_the_last_one_included() {
    let config = "[core]\n\tworktree = ../old\n[remote \"origin\"]\n\tworktree = ../not-core\n[core]\n\tworktree = ../older\n\tworktree = ../current\n";
    let named = ["../old", "../older", "../current"].map(std::path::PathBuf::from);
    assert_eq!(core_worktrees(config.as_bytes()), named);
    let scratch = tempfile::tempdir().unwrap();
    let git = scratch.path().join("modules").join("child");
    fs::create_dir_all(&git).unwrap();
    fs::write(git.join("config"), config).unwrap();
    let found = checkouts(&git);
    for worktree in &named {
        assert!(found.contains(&git.join(worktree)), "{} not in {found:?}", worktree.display());
    }
    assert!(!found.contains(&git.join("..").join("not-core")));
}

#[test]
fn a_git_directorys_own_config_and_worktrees_count_when_its_common_directory_is_elsewhere() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (common, own) = (base.join("common"), base.join("own"));
    fs::create_dir_all(&common).unwrap();
    fs::create_dir_all(own.join("worktrees").join("linked")).unwrap();
    fs::write(own.join("commondir"), "../common\n").unwrap();
    // The Git directory's own config names a checkout, and its own worktrees list another, though its common directory
    // is elsewhere: both are the repository's.
    // Relative to the Git directory, as Git reads `core.worktree`.
    fs::write(own.join("config"), "[core]\n\tworktree = named\n").unwrap();
    let named = own.join("named");
    fs::write(
        own.join("worktrees").join("linked").join("gitdir"),
        format!("{}\n", base.join("linked").join(".git").display()),
    )
    .unwrap();
    let found = checkouts(&own);
    assert!(found.contains(&named), "{found:?}");
    assert!(found.contains(&base.join("linked")), "{found:?}");
}

#[test]
fn a_value_continued_after_a_backslash_is_read_to_its_end() {
    // As Git reads it: `/cont/inued`, the line break dropped, with Windows' line breaks too.
    for config in [
        "[core]\n\tworktree = ../cont\\\ninued\n",
        "[core]\r\n\tworktree = ../cont\\\r\ninued\r\n",
    ] {
        assert_eq!(
            core_worktrees(config.as_bytes()),
            [std::path::PathBuf::from("../continued")],
            "{config:?}"
        );
    }
    // A backslash in a comment continues nothing: the next line is an entry of its own.
    let config = "[core]\n\tbare = false # a comment \\\n\tworktree = ../child\n";
    assert_eq!(core_worktrees(config.as_bytes()), [std::path::PathBuf::from("../child")]);
}

#[test]
fn an_entry_on_its_sections_header_line_is_read() {
    let config = "[core] worktree = ../same-line\n[remote \"origin\"] worktree = ../not-core\n";
    assert_eq!(core_worktrees(config.as_bytes()), [std::path::PathBuf::from("../same-line")]);
}

#[test]
fn a_core_worktree_in_config_worktree_is_a_checkout() {
    // Where `git config --worktree` writes it under `extensions.worktreeConfig`.
    let scratch = tempfile::tempdir().unwrap();
    let git = scratch.path().join("repository.git");
    fs::create_dir_all(&git).unwrap();
    fs::write(git.join("config"), "[extensions]\n\tworktreeConfig = true\n").unwrap();
    fs::write(git.join("config.worktree"), "[core]\n\tworktree = ../checkout\n").unwrap();
    assert!(checkouts(&git).contains(&git.join("..").join("checkout")));
}

#[test]
fn a_values_spaces_are_trimmed_and_kept_as_git_2_56_does() {
    // Each checked with `git config --get` 2.56.1: a space, tab or carriage return is trimmed from the ends and kept as
    // it is between other bytes; a form feed or vertical tab is never trimmed.
    for (raw, read) in [
        ("a\tb", "a\tb"),
        ("a\rb", "a\rb"),
        ("a\t\t\"b\"", "a\t\tb"),
        ("\"a\tb\"", "a\tb"),
        ("a\t", "a"),
        ("a\r", "a"),
        ("a \r\t ", "a"),
        ("\t\ra", "a"),
        ("a\x0cb\x0c", "a\x0cb\x0c"),
        ("\x0ca", "\x0ca"),
        ("a\x0bb\x0b", "a\x0bb\x0b"),
    ] {
        assert_eq!(config_value(raw.as_bytes()).0, read.as_bytes(), "{raw:?}");
    }
}

#[test]
fn a_core_worktree_in_a_linked_worktrees_own_config_worktree_is_a_checkout() {
    let scratch = tempfile::tempdir().unwrap();
    let common = scratch.path().join("repository.git");
    let own = common.join("worktrees").join("one");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("config.worktree"), "[core]\n\tworktree = ../../../elsewhere\n").unwrap();
    // Relative to the worktree's own Git directory, as Git reads it there.
    let named = own.join("..").join("..").join("..").join("elsewhere");
    assert!(checkouts(&common).contains(&named), "{:?}", checkouts(&common));
}
