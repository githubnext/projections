//! Where a checkout of the repository is found from its own `.git`, however its Git directory and common directory
//! read, and where a path that doesn't exist is placed.

use crate::programs::search;
use crate::programs::tests::{file, git_directory_in, linked_worktrees, path};
use std::fs;
use std::path::Path;

#[cfg(unix)]
#[test]
fn a_worktree_whose_git_links_to_its_pruned_record_is_still_kept_out() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (main, _, two) = linked_worktrees(&base);
    // Its `.git` a link, not a file, to its Git directory under the main one's `worktrees`, which is gone: it dangles.
    let own = main.join(".git").join("worktrees").join("two");
    fs::remove_file(two.join(".git")).unwrap();
    std::os::unix::fs::symlink(&own, two.join(".git")).unwrap();
    fs::remove_dir_all(main.join(".git").join("worktrees")).unwrap();
    file(&two.join("bin"), "git.exe");
    let installed = file(&base.join("machine"), "git.exe");
    let searched = path(&[&two.join("bin"), &base.join("machine")]);
    assert_eq!(search("git.exe", &searched, true, Some(&[&main])), Some(installed));
}

#[cfg(unix)]
#[test]
fn a_worktree_whose_git_file_names_a_link_to_its_pruned_record_is_still_kept_out() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (main, _, two) = linked_worktrees(&base);
    // Its `.git` file names a link outside the repository to its Git directory, which is gone: the link dangles.
    let alias = base.join("alias");
    std::os::unix::fs::symlink(main.join(".git").join("worktrees").join("two"), &alias).unwrap();
    fs::write(two.join(".git"), format!("gitdir: {}\n", alias.display())).unwrap();
    fs::remove_dir_all(main.join(".git").join("worktrees")).unwrap();
    file(&two.join("bin"), "git.exe");
    let installed = file(&base.join("machine"), "git.exe");
    let searched = path(&[&two.join("bin"), &base.join("machine")]);
    assert_eq!(search("git.exe", &searched, true, Some(&[&main])), Some(installed));
}

#[cfg(unix)]
#[test]
fn dangling_links_are_followed_but_never_round_a_cycle() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let existing = base.join("existing");
    fs::create_dir_all(&existing).unwrap();
    let resolved = |path: &Path| super::resolved_where_it_exists(path);
    // A dangling link to a dangling link: followed to where the last points, the rest of the path after it.
    std::os::unix::fs::symlink(existing.join("missing"), base.join("second")).unwrap();
    std::os::unix::fs::symlink(base.join("second"), base.join("first")).unwrap();
    assert_eq!(
        resolved(&base.join("first").join("inside")),
        Some(existing.join("missing").join("inside"))
    );
    // Links that point at each other place nothing.
    std::os::unix::fs::symlink(base.join("there"), base.join("here")).unwrap();
    std::os::unix::fs::symlink(base.join("here"), base.join("there")).unwrap();
    assert_eq!(resolved(&base.join("here").join("inside")), None);
}

#[test]
fn a_path_is_resolved_only_as_far_as_it_exists_and_never_up_from_what_doesnt() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let existing = base.join("existing");
    fs::create_dir_all(existing.join("present")).unwrap();
    let resolved = |path: &Path| super::resolved_where_it_exists(path);
    // What exists resolves, `..` included; the rest is kept as named.
    let canonical = existing.canonicalize().unwrap();
    assert_eq!(
        resolved(&existing.join("present").join("..").join("missing")),
        Some(canonical.join("missing"))
    );
    let stepped = resolved(&existing.join("missing").join("..").join("outside"));
    let up = resolved(&existing.join("missing").join(".."));
    if cfg!(windows) {
        // Windows reads `missing\..` by the name alone, before it looks at the file system: it is `existing`.
        assert_eq!((stepped, up), (Some(canonical.join("outside")), Some(canonical)));
    } else {
        // Elsewhere, a `..` after a part that doesn't exist can't be placed: it would read as inside `existing`.
        assert_eq!((stepped, up), (None, None));
    }
}

#[test]
fn an_excluded_root_whose_git_isnt_gits_finds_nothing() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let root = base.join("root");
    git_directory_in(&root);
    // A `commondir` that's a directory: Git wouldn't take the `.git` for a Git directory.
    fs::create_dir_all(root.join(".git").join("commondir")).unwrap();
    file(&base.join("machine"), "git.exe");
    assert_eq!(search("git.exe", &path(&[&base.join("machine")]), true, Some(&[&root])), None);
}

// Unix only: Windows reads `missing\..` by the name alone, before it looks at the file system, so there such a Git
// directory is placed (outside the repository), and a test link needs privileges a runner may not have.
#[cfg(unix)]
#[test]
fn a_checkout_whose_git_directory_cant_be_placed_or_is_named_into_the_repository_is_kept_out() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (main, _, _) = linked_worktrees(&base);
    let installed = file(&base.join("machine"), "git.exe");
    let kept_out = |checkout: &Path| {
        file(&checkout.join("bin"), "git.exe");
        let searched = path(&[&checkout.join("bin"), &base.join("machine")]);
        assert_eq!(
            search("git.exe", &searched, true, Some(&[&main])),
            Some(installed.clone()),
            "{}",
            checkout.display()
        );
    };
    // A `.git` file naming a `..` after a directory that doesn't exist: it can't be placed.
    let stepped = base.join("stepped");
    fs::create_dir_all(&stepped).unwrap();
    fs::write(stepped.join(".git"), "gitdir: missing/../elsewhere\n").unwrap();
    kept_out(&stepped);
    // Naming links that point at each other.
    let cycle = base.join("cycle");
    fs::create_dir_all(&cycle).unwrap();
    std::os::unix::fs::symlink(base.join("there"), base.join("here")).unwrap();
    std::os::unix::fs::symlink(base.join("here"), base.join("there")).unwrap();
    fs::write(cycle.join(".git"), format!("gitdir: {}\n", base.join("here").display())).unwrap();
    kept_out(&cycle);
    // Named into the repository's Git directory, though a link there leads elsewhere.
    let redirected = base.join("redirected");
    fs::create_dir_all(&redirected).unwrap();
    fs::create_dir_all(base.join("elsewhere")).unwrap();
    std::os::unix::fs::symlink(base.join("elsewhere"), main.join(".git").join("redirect")).unwrap();
    let named = main.join(".git").join("redirect").join("own");
    fs::write(redirected.join(".git"), format!("gitdir: {}\n", named.display())).unwrap();
    kept_out(&redirected);
}

#[test]
fn a_checkout_whose_git_directory_names_the_repositorys_common_directory_is_kept_out_however_it_reads() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (main, _, _) = linked_worktrees(&base);
    let installed = file(&base.join("machine"), "git.exe");
    // A checkout whose own Git directory, outside the repository, names as its `commondir` one in the repository's
    // Git directory that doesn't exist.
    let kept_out = |name: &str, common: &Path| {
        let (checkout, git) = (base.join(name), base.join(format!("{name}.git")));
        fs::create_dir_all(&git).unwrap();
        fs::write(git.join("commondir"), format!("{}\n", common.display())).unwrap();
        fs::create_dir_all(&checkout).unwrap();
        fs::write(checkout.join(".git"), format!("gitdir: {}\n", git.display())).unwrap();
        file(&checkout.join("bin"), "git.exe");
        let searched = path(&[&checkout.join("bin"), &base.join("machine")]);
        assert_eq!(
            search("git.exe", &searched, true, Some(&[&main])),
            Some(installed.clone()),
            "{name}"
        );
    };
    kept_out("missing", &main.join(".git").join("gone"));
    #[cfg(unix)]
    {
        // One that can't be placed: Windows reads `absent\..` by the name alone, so only elsewhere.
        kept_out("stepped", &base.join("absent").join("..").join("elsewhere"));
        // Named in the repository's Git directory, though a link there leads elsewhere.
        fs::create_dir_all(base.join("elsewhere")).unwrap();
        std::os::unix::fs::symlink(base.join("elsewhere"), main.join(".git").join("redirect")).unwrap();
        kept_out("redirected", &main.join(".git").join("redirect"));
    }
}

#[test]
fn an_excluded_git_directorys_own_config_names_a_checkout_its_common_directory_doesnt_record() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    // A checkout whose `.git` names its common directory elsewhere and isn't recorded under its `worktrees`; its own
    // `config.worktree` names another checkout, which has no `.git` of its own.
    let (checkout, common) = (base.join("checkout"), base.join("common"));
    fs::create_dir_all(common.join("objects")).unwrap();
    fs::create_dir_all(common.join("refs")).unwrap();
    fs::create_dir_all(checkout.join(".git")).unwrap();
    fs::write(checkout.join(".git").join("HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(checkout.join(".git").join("commondir"), format!("{}\n", common.display())).unwrap();
    fs::write(
        checkout.join(".git").join("config.worktree"),
        "[core]\n\tworktree = ../../configured\n",
    )
    .unwrap();
    file(&base.join("configured").join("bin"), "git.exe");
    let installed = file(&base.join("machine"), "git.exe");
    let searched = path(&[&base.join("configured").join("bin"), &base.join("machine")]);
    assert_eq!(search("git.exe", &searched, true, Some(&[&checkout])), Some(installed));
}
