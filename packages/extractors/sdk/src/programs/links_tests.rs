//! The links into the repository `projections doctor` lists.

use super::links_into;
use std::fs;

#[cfg(unix)]
#[test]
fn a_link_into_the_checkout_in_a_kept_directory_is_listed_and_an_ordinary_file_isnt() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (main, _, two) = crate::programs::tests::linked_worktrees(&base);
    let tool = main.join("bin").join("tool");
    fs::create_dir_all(tool.parent().unwrap()).unwrap();
    fs::write(&tool, "").unwrap();
    let machine = base.join("machine");
    fs::create_dir_all(&machine).unwrap();
    fs::write(machine.join("ordinary"), "").unwrap();
    std::os::unix::fs::symlink(&tool, machine.join("linked")).unwrap();
    // Into a sibling worktree, and dangling there: named, not resolved.
    std::os::unix::fs::symlink(two.join("gone"), machine.join("dangling")).unwrap();
    // Out of the repository, or to a directory in it: not listed.
    std::os::unix::fs::symlink(machine.join("ordinary"), machine.join("elsewhere")).unwrap();
    std::os::unix::fs::symlink(main.join("bin"), machine.join("directory")).unwrap();
    let path = std::env::join_paths([&machine, &main.join("bin")]).unwrap();
    assert_eq!(
        links_into(&path, &[&main], false),
        [(machine.join("dangling"), two.join("gone")), (machine.join("linked"), tool)]
    );
}
