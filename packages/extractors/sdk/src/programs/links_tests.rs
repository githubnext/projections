//! The links into the repository `projections doctor` lists.

#[cfg(unix)]
use super::links_into;
#[cfg(unix)]
use crate::programs::Held;
#[cfg(unix)]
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
    // Into a checkout whose `.git` names a Git directory that can't be placed (links that go round, or a `..` after a
    // directory that doesn't exist): it can't be shown to be outside the repository, so it's listed as that.
    std::os::unix::fs::symlink(base.join("there"), base.join("here")).unwrap();
    std::os::unix::fs::symlink(base.join("here"), base.join("there")).unwrap();
    let unplaced = |name: &str, gitdir: &str| {
        let checkout = base.join(name);
        fs::create_dir_all(checkout.join("bin")).unwrap();
        fs::write(checkout.join(".git"), format!("gitdir: {gitdir}\n")).unwrap();
        let tool = checkout.join("bin").join("tool");
        fs::write(&tool, "").unwrap();
        std::os::unix::fs::symlink(&tool, machine.join(name)).unwrap();
        tool
    };
    let cycle = unplaced("cycle", &base.join("here").to_string_lossy());
    let missing = unplaced("missing", "missing/../elsewhere");
    let path = std::env::join_paths([&machine, &main.join("bin")]).unwrap();
    assert_eq!(
        links_into(&path, &[&main], false),
        [
            (machine.join("aliased"), main.join("bin").join("missing"), Held::Inside),
            (machine.join("chained"), main.join("bin").join("gone"), Held::Inside),
            (machine.join("cycle"), cycle, Held::Unplaced),
            (machine.join("dangling"), two.join("gone"), Held::Inside),
            (
                machine.join("escaped"),
                main.join("..").join("elsewhere").join("missing"),
                Held::Inside
            ),
            (machine.join("linked"), tool, Held::Inside),
            (machine.join("missing"), missing, Held::Unplaced),
            (machine.join("stepped"), stepped, Held::Inside)
        ]
    );
}
