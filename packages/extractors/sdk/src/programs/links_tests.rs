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
    // A dangling target is resolved as far as it exists, and taken as named too: one that names the repository before a
    // `..` is listed as named, and one through a link to a directory in it as it resolves.
    std::os::unix::fs::symlink(main.join("..").join("elsewhere").join("missing"), machine.join("escaped")).unwrap();
    let outside = base.join("outside");
    fs::create_dir_all(&outside).unwrap();
    std::os::unix::fs::symlink(main.join("bin"), outside.join("alias")).unwrap();
    std::os::unix::fs::symlink(outside.join("alias").join("missing"), machine.join("aliased")).unwrap();
    // A dangling link to another dangling link, outside the repository, that points into it.
    std::os::unix::fs::symlink(main.join("bin").join("gone"), base.join("hop")).unwrap();
    std::os::unix::fs::symlink(base.join("hop"), machine.join("chained")).unwrap();
    // A `..` after a directory in the repository that doesn't exist: it can't be placed, but it's named there.
    let stepped = main.join("missing").join("..").join("tool");
    std::os::unix::fs::symlink(&stepped, machine.join("stepped")).unwrap();
    let path = std::env::join_paths([&machine, &main.join("bin")]).unwrap();
    assert_eq!(
        links_into(&path, &[&main], false),
        [
            (machine.join("aliased"), main.join("bin").join("missing")),
            (machine.join("chained"), main.join("bin").join("gone")),
            (machine.join("dangling"), two.join("gone")),
            (machine.join("escaped"), main.join("..").join("elsewhere").join("missing")),
            (machine.join("linked"), tool),
            (machine.join("stepped"), stepped)
        ]
    );
}
