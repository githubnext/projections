use super::*;
use std::os::unix::fs::{PermissionsExt, symlink};

/// A working tree with `node_modules/left-pad` installed, canonical, and an empty copy.
fn installed() -> (tempfile::TempDir, PathBuf, tempfile::TempDir) {
    let repository = tempfile::tempdir().unwrap();
    let modules = fs::canonicalize(repository.path()).unwrap().join("node_modules");
    fs::create_dir_all(modules.join("left-pad")).unwrap();
    (repository, modules, tempfile::tempdir().unwrap())
}

#[test]
fn a_leased_workspace_keeps_nothing_an_interrupted_run_lent_it() {
    let (repository, modules, copy) = installed();
    fs::create_dir_all(repository.path().join("app").join("node_modules")).unwrap();
    // The copy's own install wins over the working tree's.
    fs::create_dir_all(copy.path().join("app").join("node_modules")).unwrap();
    let slot = tempfile::tempdir().unwrap();
    let record = slot.path().join("lent.json");
    let files = ["app/index.js".to_owned()];
    let lent = lend(repository.path(), copy.path(), &files, Some(&record)).unwrap();
    let lent_modules = copy.path().join("node_modules");
    assert!(!fs::symlink_metadata(&lent_modules).unwrap().is_symlink());
    assert_eq!(fs::read_link(lent_modules.join("left-pad")).unwrap(), modules.join("left-pad"));
    assert_eq!(fs::read_dir(copy.path().join("app").join("node_modules")).unwrap().count(), 0);
    // Interrupted: what it lent stays, and the next lease reclaims it, leaving what the links pointed to.
    std::mem::forget(lent);
    reclaim(&record).unwrap();
    assert!(fs::symlink_metadata(&lent_modules).is_err());
    assert!(!record.exists());
    assert!(modules.join("left-pad").is_dir());
    // A run that ends removes its own.
    drop(lend(repository.path(), copy.path(), &files, Some(&record)).unwrap());
    assert!(fs::symlink_metadata(&lent_modules).is_err());
    assert!(modules.join("left-pad").is_dir());
}

#[test]
fn what_cannot_be_removed_stays_recorded_and_stops_the_lease() {
    let (repository, _, copy) = installed();
    let slot = tempfile::tempdir().unwrap();
    let record = slot.path().join("lent.json");
    let lent = lend(repository.path(), copy.path(), &["index.js".to_owned()], Some(&record)).unwrap();
    // The copy's directory can't be written, so the node_modules made in it can't be removed.
    fs::set_permissions(copy.path(), fs::Permissions::from_mode(0o500)).unwrap();
    drop(lent);
    let error = reclaim(&record).unwrap_err();
    fs::set_permissions(copy.path(), fs::Permissions::from_mode(0o700)).unwrap();
    assert!(format!("{error:#}").contains("projections workspace clean"), "{error:#}");
    assert!(record.exists());
    reclaim(&record).unwrap();
    assert!(fs::symlink_metadata(copy.path().join("node_modules")).is_err());
    assert!(!record.exists());
}

#[test]
fn what_cannot_be_linked_is_said_not_claimed() {
    let (repository, _, copy) = installed();
    fs::set_permissions(copy.path(), fs::Permissions::from_mode(0o500)).unwrap();
    let lent = lend(repository.path(), copy.path(), &["index.js".to_owned()], None).unwrap();
    fs::set_permissions(copy.path(), fs::Permissions::from_mode(0o700)).unwrap();
    assert!(lent.made.is_empty());
    let limitations = lent.limitations();
    assert!(
        limitations[0].contains("node_modules (") && limitations[0].contains("Developer Mode"),
        "{limitations:?}"
    );
}

#[test]
fn nothing_is_lent_through_a_link_or_from_outside_the_repository() {
    let repository = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let copy = tempfile::tempdir().unwrap();
    // A working-tree node_modules that is a link out of the repository isn't lent.
    fs::create_dir_all(outside.path().join("node_modules")).unwrap();
    symlink(outside.path().join("node_modules"), repository.path().join("node_modules")).unwrap();
    // Nor one whose way in the copy passes a link out of it.
    fs::create_dir_all(repository.path().join("a").join("b").join("node_modules")).unwrap();
    symlink(outside.path(), copy.path().join("a")).unwrap();
    let lent = lend(repository.path(), copy.path(), &["a/b/index.js".to_owned()], None).unwrap();
    assert!(lent.made.is_empty() && lent.failed.is_empty());
    assert!(fs::symlink_metadata(copy.path().join("node_modules")).is_err());
    assert!(fs::symlink_metadata(outside.path().join("b")).is_err());
}

/// A workspace package, a link to the repository's own source, loads the copy's source when the copy holds it, and
/// the working tree's, said, when it doesn't; scoped packages and dot-entries are linked one by one too.
#[test]
fn a_workspace_package_loads_the_copys_source_when_it_holds_it() {
    let (repository, modules, copy) = installed();
    let root = fs::canonicalize(repository.path()).unwrap();
    for package in ["packages/model", "packages/other"] {
        fs::create_dir_all(root.join(package)).unwrap();
    }
    fs::create_dir_all(modules.join("@repo")).unwrap();
    fs::create_dir_all(modules.join(".bin")).unwrap();
    symlink("../../packages/model", modules.join("@repo").join("model")).unwrap();
    symlink("../packages/other", modules.join("other")).unwrap();
    fs::create_dir_all(copy.path().join("packages").join("model")).unwrap();
    let lent = lend(repository.path(), copy.path(), &["packages/model/index.js".to_owned()], None).unwrap();
    let lent_modules = copy.path().join("node_modules");
    assert!(!fs::symlink_metadata(lent_modules.join("@repo")).unwrap().is_symlink());
    assert_eq!(
        fs::read_link(lent_modules.join("@repo").join("model")).unwrap(),
        copy.path().join("packages/model")
    );
    assert_eq!(fs::read_link(lent_modules.join("other")).unwrap(), modules.join("other"));
    assert_eq!(fs::read_link(lent_modules.join(".bin")).unwrap(), modules.join(".bin"));
    assert_eq!(lent.linked_source(|_| false), ["other → packages/other"]);
    assert!(lent.linked_source(|path| path == "packages/other").is_empty());
    assert!(lent.limitations().iter().any(|text| text.contains("other → packages/other")));
    // No lockfile says whether an installed package imports the workspace package, so the run says one may.
    assert!(
        lent.limitations()
            .iter()
            .any(|text| text.contains("workspace packages (@repo/model)"))
    );
}
