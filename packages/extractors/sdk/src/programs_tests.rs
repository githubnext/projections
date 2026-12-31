//! How a program is found without trust, and where a checkout begins.

use super::{enclosing_checkout, search, within};
use std::fs;
use std::path::{Path, PathBuf};

/// An empty file named `name` in `directory`, made with the directory.
fn file(directory: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(directory).unwrap();
    let file = directory.join(name);
    fs::write(&file, "").unwrap();
    file
}

fn path(directories: &[&Path]) -> std::ffi::OsString {
    std::env::join_paths(directories).unwrap()
}

/// A `.git` directory Git takes for a checkout's: one holding `HEAD`, `objects` and `refs`.
fn git_directory_in(directory: &Path) {
    let dot_git = directory.join(".git");
    fs::create_dir_all(dot_git.join("objects")).unwrap();
    fs::create_dir_all(dot_git.join("refs")).unwrap();
    fs::write(dot_git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
}

#[test]
fn a_path_is_within_a_root_by_its_components_and_on_windows_regardless_of_case() {
    let (root, inside, folded) = (Path::new("/srv/repo"), Path::new("/srv/repo/bin"), Path::new("/SRV/Repo/bin"));
    assert!(within(inside, root, false));
    assert!(!within(folded, root, false));
    assert!(within(folded, root, true));
    assert!(within(root, root, true));
    // A sibling whose name starts with the root's isn't inside it.
    assert!(!within(Path::new("/srv/repository/bin"), root, true));
    assert!(!within(Path::new("/srv"), root, true));
}

#[test]
fn git_is_first_found_outside_the_checkout_a_subdirectory_is_in() {
    let scratch = tempfile::tempdir().unwrap();
    // As the SDK names a path, which on Windows drops the verbatim prefix `canonicalize` adds.
    let root = crate::canonical(scratch.path()).unwrap().join("checkout");
    git_directory_in(&root);
    fs::create_dir_all(root.join("packages").join("app")).unwrap();
    assert_eq!(enclosing_checkout(&root.join("packages").join("app")), root);
    assert_eq!(enclosing_checkout(&root), root);
    // Git passes over a `.git` it can't take for a checkout's, an empty one or one missing `objects`, and so does this.
    fs::create_dir_all(root.join("packages").join(".git")).unwrap();
    fs::create_dir_all(root.join("packages").join("app").join(".git").join("refs")).unwrap();
    fs::write(root.join("packages").join("app").join(".git").join("HEAD"), "x").unwrap();
    assert_eq!(enclosing_checkout(&root.join("packages").join("app")), root);
    // A checkout's `.git` may be a file (a worktree, a submodule) naming its Git directory.
    let worktree = crate::canonical(scratch.path()).unwrap().join("worktree");
    fs::create_dir_all(worktree.join("src")).unwrap();
    fs::write(worktree.join(".git"), "gitdir: ../checkout/.git\n").unwrap();
    assert_eq!(enclosing_checkout(&worktree.join("src")), worktree);
}

#[test]
fn a_git_file_is_a_checkouts_only_when_it_names_a_git_directory() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (repo, sub) = (base.join("repo"), base.join("repo").join("sub"));
    git_directory_in(&repo);
    fs::create_dir_all(sub.join("deeper")).unwrap();
    fs::create_dir_all(repo.join("plain")).unwrap();
    // Git stops at none of these with a checkout, so the boundary stays the repository's.
    for planted in [
        "",
        "junk\n",
        "gitdir:../.git\n",
        "gitdir: \n",
        "gitdir: missing\n",
        "gitdir: ../plain\n",
    ] {
        fs::write(sub.join(".git"), planted).unwrap();
        assert_eq!(enclosing_checkout(&sub.join("deeper")), repo, "{planted:?}");
    }
    // One naming a Git directory, relative or absolute, is a boundary.
    fs::write(sub.join(".git"), "gitdir: ../.git\r\n").unwrap();
    assert_eq!(enclosing_checkout(&sub.join("deeper")), sub);
    fs::write(sub.join(".git"), format!("gitdir: {}\n", repo.join(".git").display())).unwrap();
    assert_eq!(enclosing_checkout(&sub.join("deeper")), sub);
}

#[cfg(unix)]
#[test]
fn a_git_file_naming_a_git_directory_whose_path_isnt_utf_8_is_a_checkouts() {
    use std::os::unix::ffi::OsStrExt;
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let named = base.join(std::ffi::OsStr::from_bytes(b"caf\xe9"));
    // Some file systems (APFS) refuse a name that isn't UTF-8; Linux's take it, and CI runs this there.
    if fs::create_dir_all(&named).is_err() {
        return;
    }
    git_directory_in(&named);
    let worktree = base.join("worktree");
    fs::create_dir_all(worktree.join("src")).unwrap();
    let mut gitfile = b"gitdir: ".to_vec();
    gitfile.extend_from_slice(named.join(".git").as_os_str().as_bytes());
    gitfile.push(b'\n');
    fs::write(worktree.join(".git"), gitfile).unwrap();
    assert_eq!(enclosing_checkout(&worktree.join("src")), worktree);
}

#[test]
fn a_checkout_inside_a_home_directory_checkout_still_finds_the_homes_git() {
    // A dotfiles checkout at the home directory, Git installed under it, and the checkout examined below it.
    let scratch = tempfile::tempdir().unwrap();
    let home = crate::canonical(scratch.path()).unwrap().join("home");
    git_directory_in(&home);
    let installed = home.join(".local").join("bin");
    let git = file(&installed, "git");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let checkout = home.join("projects").join("app");
    git_directory_in(&checkout);
    fs::create_dir_all(checkout.join("src")).unwrap();
    let root = enclosing_checkout(&checkout.join("src"));
    assert_eq!(root, checkout);
    // The pre-root probe excludes the checkout, not the home directory, so the home's Git is found.
    let excluded: [&Path; 2] = [&root, &checkout.join("src")];
    assert_eq!(search("git", &path(&[&installed]), false, Some(&excluded)), Some(git));
}

#[cfg(unix)]
#[test]
fn a_checkouts_git_directory_reached_through_a_link_is_its() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (checkout, metadata) = (base.join("checkout"), base.join("metadata"));
    git_directory_in(&metadata);
    fs::create_dir_all(checkout.join("src")).unwrap();
    std::os::unix::fs::symlink(metadata.join(".git"), checkout.join(".git")).unwrap();
    assert_eq!(enclosing_checkout(&checkout.join("src")), checkout);
}

#[test]
fn a_git_directory_is_one_git_takes_its_head_and_its_common_directory_as_git_does() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let root = base.join("checkout");
    git_directory_in(&root);
    // A nested `.git` whose `HEAD` Git rejects is passed over, as Git passes it over.
    let nested = root.join("vendor").join("lib");
    fs::create_dir_all(nested.join(".git").join("objects")).unwrap();
    fs::create_dir_all(nested.join(".git").join("refs")).unwrap();
    fs::write(nested.join(".git").join("HEAD"), "junk\n").unwrap();
    fs::create_dir_all(nested.join("src")).unwrap();
    assert_eq!(enclosing_checkout(&nested.join("src")), root);
    // An object ID is a `HEAD` too.
    fs::write(nested.join(".git").join("HEAD"), format!("{}\n", "a".repeat(40))).unwrap();
    assert_eq!(enclosing_checkout(&nested.join("src")), nested);
    // A `.git` keeping its objects and refs in the directory its `commondir` names is a checkout's.
    let linked = base.join("linked");
    fs::create_dir_all(linked.join(".git")).unwrap();
    fs::write(linked.join(".git").join("HEAD"), "ref: refs/heads/topic\n").unwrap();
    fs::write(linked.join(".git").join("commondir"), "../../checkout/.git\n").unwrap();
    fs::create_dir_all(linked.join("src")).unwrap();
    assert_eq!(enclosing_checkout(&linked.join("src")), linked);
}

#[cfg(unix)]
#[test]
fn a_head_that_links_outside_refs_is_not_gits() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (outer, inner) = (base.join("outer"), base.join("outer").join("inner"));
    git_directory_in(&outer);
    fs::create_dir_all(inner.join(".git").join("objects")).unwrap();
    fs::create_dir_all(inner.join(".git").join("refs")).unwrap();
    std::os::unix::fs::symlink("/etc/hosts", inner.join(".git").join("HEAD")).unwrap();
    assert_eq!(enclosing_checkout(&inner), outer);
    // Nor do a whole `refs` and a name that only starts with it, since Git asks for `refs/`.
    for target in ["refs", "refs-evil/heads/main"] {
        fs::remove_file(inner.join(".git").join("HEAD")).unwrap();
        std::os::unix::fs::symlink(target, inner.join(".git").join("HEAD")).unwrap();
        assert_eq!(enclosing_checkout(&inner), outer, "{target}");
    }
    // One that links into `refs/` is.
    fs::remove_file(inner.join(".git").join("HEAD")).unwrap();
    std::os::unix::fs::symlink("refs/heads/main", inner.join(".git").join("HEAD")).unwrap();
    assert_eq!(enclosing_checkout(&inner), inner);
}

#[test]
fn with_only_a_git_git_rejects_above_the_highest_one_is_the_boundary() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (outer, inner) = (base.join("outer"), base.join("outer").join("inner"));
    fs::create_dir_all(outer.join(".git")).unwrap();
    fs::create_dir_all(inner.join(".git")).unwrap();
    fs::create_dir_all(inner.join("sub")).unwrap();
    // Excluding too much is safe, and too little isn't.
    assert_eq!(enclosing_checkout(&inner.join("sub")), outer);
}

/// A main checkout in `base` with two linked worktrees beside it, as `git worktree add` lays them out: each worktree's
/// `.git` file names its Git directory under the main one's `worktrees`, which names it back in `gitdir`.
pub(crate) fn linked_worktrees(base: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let main = base.join("main");
    git_directory_in(&main);
    let mut worktrees = Vec::new();
    for name in ["one", "two"] {
        let worktree = base.join(name);
        let git = main.join(".git").join("worktrees").join(name);
        fs::create_dir_all(&git).unwrap();
        fs::write(git.join("HEAD"), "ref: refs/heads/topic\n").unwrap();
        fs::write(git.join("commondir"), "../..\n").unwrap();
        fs::write(git.join("gitdir"), format!("{}\n", worktree.join(".git").display())).unwrap();
        fs::create_dir_all(&worktree).unwrap();
        fs::write(worktree.join(".git"), format!("gitdir: {}\n", git.display())).unwrap();
        worktrees.push(worktree);
    }
    let two = worktrees.pop().unwrap();
    (main, worktrees.pop().unwrap(), two)
}

#[test]
fn a_program_is_never_found_in_another_checkout_of_the_excluded_ones_repository() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (main, one, two) = linked_worktrees(&base);
    // As Windows names it, so no execute bit is asked for.
    file(&two.join("bin"), "git.exe");
    file(&main.join("bin"), "git.exe");
    let installed = file(&base.join("machine"), "git.exe");
    let searched = path(&[&two.join("bin"), &main.join("bin"), &base.join("machine")]);
    // Examining one worktree, neither its sibling's `bin` nor the main checkout's is searched.
    assert_eq!(search("git.exe", &searched, true, Some(&[&one])), Some(installed.clone()));
    // Nor, examining the main checkout, its worktrees'.
    assert_eq!(search("git.exe", &searched, true, Some(&[&main])), Some(installed));
    // A worktree Git records that is gone is no reason to find nothing.
    fs::remove_dir_all(&two).unwrap();
    assert!(search("git.exe", &path(&[&base.join("machine")]), true, Some(&[&one])).is_some());
}

#[cfg(unix)]
#[test]
fn a_main_checkout_whose_git_links_elsewhere_is_still_kept_out() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (main, one) = (base.join("main"), base.join("one"));
    // The main checkout's metadata lives elsewhere, its `.git` a link to it, and a worktree is recorded through the link.
    let metadata = base.join("metadata");
    git_directory_in(&metadata);
    fs::rename(metadata.join(".git"), base.join("store")).unwrap();
    fs::create_dir_all(&main).unwrap();
    std::os::unix::fs::symlink(base.join("store"), main.join(".git")).unwrap();
    let git = main.join(".git").join("worktrees").join("one");
    fs::create_dir_all(&git).unwrap();
    fs::write(git.join("HEAD"), "ref: refs/heads/topic\n").unwrap();
    fs::write(git.join("commondir"), "../..\n").unwrap();
    fs::write(git.join("gitdir"), format!("{}\n", one.join(".git").display())).unwrap();
    fs::create_dir_all(&one).unwrap();
    fs::write(one.join(".git"), format!("gitdir: {}\n", git.display())).unwrap();
    file(&main.join("bin"), "git.exe");
    let installed = file(&base.join("machine"), "git.exe");
    let searched = path(&[&main.join("bin"), &base.join("machine")]);
    assert_eq!(search("git.exe", &searched, true, Some(&[&one])), Some(installed));
}

#[cfg(unix)]
#[test]
fn a_checkout_whose_git_links_into_another_keeps_that_one_out_too() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (top, other) = (base.join("top"), base.join("other"));
    git_directory_in(&other);
    fs::create_dir_all(&top).unwrap();
    std::os::unix::fs::symlink(other.join(".git"), top.join(".git")).unwrap();
    file(&other.join("bin"), "git.exe");
    let installed = file(&base.join("machine"), "git.exe");
    let searched = path(&[&other.join("bin"), &base.join("machine")]);
    assert_eq!(search("git.exe", &searched, true, Some(&[&top])), Some(installed));
}

/// A bare repository `repo.git` in `base` with linked worktrees `one` and `two` beside it, as `git worktree add` lays
/// them out from one.
pub(crate) fn bare_with_worktrees(base: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let bare = base.join("repo.git");
    for directory in ["objects", "refs"] {
        fs::create_dir_all(bare.join(directory)).unwrap();
    }
    fs::write(bare.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    let mut worktrees = Vec::new();
    for name in ["one", "two"] {
        let worktree = base.join(name);
        let git = bare.join("worktrees").join(name);
        fs::create_dir_all(&git).unwrap();
        fs::write(git.join("HEAD"), "ref: refs/heads/topic\n").unwrap();
        fs::write(git.join("commondir"), "../..\n").unwrap();
        fs::write(git.join("gitdir"), format!("{}\n", worktree.join(".git").display())).unwrap();
        fs::create_dir_all(&worktree).unwrap();
        fs::write(worktree.join(".git"), format!("gitdir: {}\n", git.display())).unwrap();
        worktrees.push(worktree);
    }
    let two = worktrees.pop().unwrap();
    (bare, worktrees.pop().unwrap(), two)
}

#[test]
fn a_bare_repository_excluded_alone_keeps_its_worktrees_out() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (bare, _, two) = bare_with_worktrees(&base);
    file(&two.join("bin"), "git.exe");
    let installed = file(&base.join("machine"), "git.exe");
    let searched = path(&[&two.join("bin"), &base.join("machine")]);
    assert_eq!(search("git.exe", &searched, true, Some(&[&bare])), Some(installed.clone()));
    // So does a worktree's own Git directory under `worktrees`, excluded alone.
    let own = bare.join("worktrees").join("one");
    assert_eq!(search("git.exe", &searched, true, Some(&[&own])), Some(installed));
}

#[cfg(unix)]
#[test]
fn a_main_checkout_nothing_records_is_kept_out_by_its_own_git() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (main, one) = (base.join("main"), base.join("one"));
    // The main checkout's `.git` links to metadata elsewhere, and the worktree was recorded through the link's resolved
    // path, as `git worktree add` records it: nothing under the Git directory names the main checkout, and Git itself
    // lists the metadata as the main worktree.
    let metadata = base.join("metadata");
    git_directory_in(&metadata);
    let store = base.join("store");
    fs::rename(metadata.join(".git"), &store).unwrap();
    fs::create_dir_all(&main).unwrap();
    std::os::unix::fs::symlink(&store, main.join(".git")).unwrap();
    let git = store.join("worktrees").join("one");
    fs::create_dir_all(&git).unwrap();
    fs::write(git.join("HEAD"), "ref: refs/heads/topic\n").unwrap();
    fs::write(git.join("commondir"), "../..\n").unwrap();
    fs::write(git.join("gitdir"), format!("{}\n", one.join(".git").display())).unwrap();
    fs::create_dir_all(&one).unwrap();
    fs::write(one.join(".git"), format!("gitdir: {}\n", git.display())).unwrap();
    file(&main.join("bin"), "git.exe");
    let installed = file(&base.join("machine"), "git.exe");
    let searched = path(&[&main.join("bin"), &base.join("machine")]);
    assert_eq!(search("git.exe", &searched, true, Some(&[&one])), Some(installed));
    assert_eq!(super::kept_directories(&searched, &[&one], true), [base.join("machine")]);
}

#[test]
fn a_worktree_whose_record_was_pruned_is_still_kept_out() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (main, _, two) = linked_worktrees(&base);
    // Its `.git` file still names its Git directory under the main one's `worktrees`, which is gone.
    fs::remove_dir_all(main.join(".git").join("worktrees")).unwrap();
    file(&two.join("bin"), "git.exe");
    let installed = file(&base.join("machine"), "git.exe");
    let searched = path(&[&two.join("bin"), &base.join("machine")]);
    assert_eq!(search("git.exe", &searched, true, Some(&[&main])), Some(installed));
}

#[test]
fn another_repositorys_checkout_stays_searchable() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (main, _, _) = linked_worktrees(&base);
    let other = base.join("other");
    git_directory_in(&other);
    let installed = file(&other.join("bin"), "git.exe");
    let searched = path(&[&other.join("bin")]);
    assert_eq!(search("git.exe", &searched, true, Some(&[&main])), Some(installed));
    assert_eq!(super::kept_directories(&searched, &[&main], true), [other.join("bin")]);
}

#[cfg(unix)]
#[test]
fn a_fifo_in_a_git_directory_is_never_read() {
    use std::os::unix::ffi::OsStrExt;
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let fifo = |path: &Path| {
        let _ = fs::remove_file(path);
        let name = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
        // SAFETY: `name` is a NUL-terminated path that outlives the call, which only reads it.
        assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0, "{}", path.display());
    };
    // A `commondir`, a `HEAD` or a `.git` file that is a FIFO: no Git directory, and no checkout.
    let (common, head, gitfile) = (base.join("common"), base.join("head"), base.join("gitfile"));
    git_directory_in(&common);
    fifo(&common.join(".git").join("commondir"));
    git_directory_in(&head);
    fifo(&head.join(".git").join("HEAD"));
    fs::create_dir_all(&gitfile).unwrap();
    fifo(&gitfile.join(".git"));
    // A `config`, a `config.worktree` or a worktree's `gitdir` that is a FIFO, in a Git directory: passed over.
    let configured = base.join("configured");
    git_directory_in(&configured);
    fifo(&configured.join(".git").join("config"));
    fifo(&configured.join(".git").join("config.worktree"));
    fs::create_dir_all(configured.join(".git").join("worktrees").join("one")).unwrap();
    fifo(&configured.join(".git").join("worktrees").join("one").join("gitdir"));
    let installed = file(&base.join("machine"), "git.exe");
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let taken = [&common, &head].map(|top| super::is_git_directory(&top.join(".git")));
        let checkout = super::git_directory(&gitfile.join(".git"));
        let checkouts = super::checkouts(&configured.join(".git"));
        let searched = path(&[&base.join("machine")]);
        // Excluded, a `.git` Git wouldn't take names no repository to keep out, so nothing is found; one whose configs
        // alone are FIFOs is kept out as any other.
        let found = [&common, &head, &gitfile].map(|top| search("git.exe", &searched, true, Some(&[top])));
        let beside = search("git.exe", &searched, true, Some(&[&configured]));
        sender.send((taken, checkout, checkouts, found, beside, configured)).unwrap();
    });
    let (taken, checkout, checkouts, found, beside, configured) = receiver
        .recv_timeout(std::time::Duration::from_secs(10))
        .expect("reading a FIFO blocked");
    assert_eq!(taken, [false, false]);
    assert!(!checkout);
    assert_eq!(checkouts, [configured]);
    assert_eq!(found, [None, None, None]);
    assert_eq!(beside, Some(installed));
}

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

#[test]
fn a_path_is_resolved_only_as_far_as_it_exists_and_never_up_from_what_doesnt() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let existing = base.join("existing");
    fs::create_dir_all(existing.join("present")).unwrap();
    let resolved = |path: &Path| super::roots::resolved_where_it_exists(path);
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
    let resolved = |path: &Path| super::roots::resolved_where_it_exists(path);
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
