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
    // No lockfile says whether an installed package imports @repo/model, so one may, loading the working tree's: it
    // counts as linked source, as the package the copy doesn't hold does.
    assert_eq!(
        lent.linked_source(|_| false),
        ["@repo/model → packages/model", "other → packages/other"]
    );
    assert_eq!(
        lent.linked_source(|path| path == "packages/other"),
        ["@repo/model → packages/model"]
    );
    let limitations = lent.limitations();
    let says = |text: &str| limitations.iter().any(|limitation| limitation.contains(text));
    assert!(says("Not cached") && says("other → packages/other") && says("workspace packages (@repo/model)"));
    assert!(says("node_modules/.bin") && says("(@repo/model, other)"), "{limitations:?}");
}

/// Cleanup never follows a link: when a directory on the way to what it made, or that directory itself, isn't what
/// lending made, it is left alone, and a leased workspace keeps it recorded and isn't used.
#[test]
fn cleanup_never_follows_a_changed_ancestor() {
    let (repository, _, copy) = installed();
    fs::create_dir_all(repository.path().join("a").join("node_modules").join("left-pad")).unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let kept = elsewhere.path().join("node_modules").join("keep");
    fs::create_dir_all(&kept).unwrap();
    let slot = tempfile::tempdir().unwrap();
    let record = slot.path().join("lent.json");
    for recorded in [Some(record.as_path()), None] {
        fs::create_dir_all(copy.path().join("a")).unwrap();
        let lent = lend(repository.path(), copy.path(), &["a/index.js".to_owned()], recorded).unwrap();
        assert!(fs::symlink_metadata(copy.path().join("a").join("node_modules")).unwrap().is_dir());
        // The directory holding what it made is swapped for a link to one with a real node_modules.
        fs::rename(copy.path().join("a"), copy.path().join("moved")).unwrap();
        symlink(elsewhere.path(), copy.path().join("a")).unwrap();
        drop(lent);
        assert!(kept.is_dir(), "followed the link into another node_modules");
        if recorded.is_some() {
            let error = reclaim(&record).unwrap_err();
            assert!(format!("{error:#}").contains("projections workspace clean"), "{error:#}");
            assert!(kept.is_dir() && record.exists());
            fs::remove_file(&record).unwrap();
        }
        fs::remove_file(copy.path().join("a")).unwrap();
        fs::remove_dir_all(copy.path().join("moved")).unwrap();
    }
    // Nor does it remove a directory that replaced the one it made.
    fs::create_dir_all(copy.path().join("a")).unwrap();
    let lent = lend(repository.path(), copy.path(), &["a/index.js".to_owned()], Some(&record)).unwrap();
    let made = copy.path().join("a").join("node_modules");
    fs::rename(&made, copy.path().join("made")).unwrap();
    fs::create_dir_all(made.join("keep")).unwrap();
    drop(lent);
    assert!(made.join("keep").is_dir());
    assert!(reclaim(&record).is_err());
}

/// A workspace package beside a lent `.bin` counts as linked source, whatever the lockfile says: its executables run
/// the working tree's source even when the copy holds the revision's and no installed package imports it.
#[test]
fn a_workspace_packages_executables_count_as_linked_source() {
    let (repository, modules, copy) = installed();
    let root = fs::canonicalize(repository.path()).unwrap();
    fs::create_dir_all(root.join("packages").join("tool")).unwrap();
    fs::create_dir_all(modules.join(".bin")).unwrap();
    symlink("../packages/tool", modules.join("tool")).unwrap();
    let lockfile = r#"{"lockfileVersion": 3, "packages": {"node_modules/tool": {"resolved": "packages/tool", "link": true},
        "node_modules/left-pad": {"version": "1.0.0"}}}"#;
    fs::write(root.join("package-lock.json"), lockfile).unwrap();
    fs::create_dir_all(copy.path().join("packages").join("tool")).unwrap();
    let lent = lend(repository.path(), copy.path(), &["packages/tool/package.json".to_owned()], None).unwrap();
    assert!(lent.transitive.is_empty() && lent.unheld.is_empty());
    assert_eq!(lent.linked_source(|_| false), ["tool → packages/tool"]);
    assert!(lent.linked_source(|path| path == "packages/tool").is_empty());
}

/// A leased workspace keeps an install of its own only when the lockfile it was installed from is the one the run
/// uses, and only the `node_modules` in the install's own directory; any other where the run's imports resolve,
/// recorded or not, is removed without following a link, its record first and everything prepared there made due
/// again, and one the revision tracks is left alone.
#[test]
fn a_workspace_keeps_only_an_install_from_the_runs_lockfile() {
    let copy = tempfile::tempdir().unwrap();
    let slot = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    let records = crate::environment::Records::new(slot.path().to_path_buf());
    let prepared = slot.path().join("prepare.json");
    fs::write(&prepared, r#"{"steps": {"node-install": {"status": "succeeded", "key": "old"}}}"#).unwrap();
    let install = |directory: &str, blob: &str| retained::Install {
        directory: directory.to_owned(),
        lockfile: format!("{directory}/yarn.lock").trim_start_matches('/').to_owned(),
        blob: blob.to_owned(),
    };
    let same = |_: &str, blob: &str| blob == "same";
    retained::installed(Some(&records), &[install("apps/web", "same"), install("apps/api", "old")]).unwrap();
    // One no record explains, the run's own in apps/web, and another commit's in apps/api.
    for modules in ["node_modules", "apps/web/node_modules", "apps/api/node_modules"] {
        fs::create_dir_all(copy.path().join(modules).join("left-pad")).unwrap();
    }
    fs::create_dir_all(elsewhere.path().join("keep")).unwrap();
    fs::create_dir_all(copy.path().join("tools")).unwrap();
    symlink(elsewhere.path(), copy.path().join("tools/node_modules")).unwrap();
    // The revision tracks vendor/node_modules/x.js; an earlier run left a package beside it.
    fs::create_dir_all(copy.path().join("vendor/node_modules/stale")).unwrap();
    fs::create_dir_all(copy.path().join("vendor/node_modules/@scope/stale")).unwrap();
    fs::write(copy.path().join("vendor/node_modules/x.js"), "").unwrap();
    // And a file beside a tracked one in a package it tracks part of.
    fs::create_dir_all(copy.path().join("vendor/node_modules/dep")).unwrap();
    fs::write(copy.path().join("vendor/node_modules/dep/package.json"), "{}").unwrap();
    fs::write(copy.path().join("vendor/node_modules/dep/index.js"), "").unwrap();
    // A file tracked under another case stays where the file system holds it as that file (a case-insensitive one),
    // and one only another case of a tracked name goes where it doesn't.
    fs::write(copy.path().join("vendor/node_modules/dep/README.md"), "").unwrap();
    let insensitive = copy.path().join("vendor/node_modules/dep/readme.md").exists();
    fs::create_dir_all(copy.path().join("vendor/node_modules/Dep")).unwrap();
    fs::write(copy.path().join("vendor/node_modules/Dep/index.js"), "").unwrap();
    // Where Dep and dep are different directories, Dep/index.js is tracked and dep/index.js, beside dep's tracked
    // package.json, isn't.
    fs::write(copy.path().join("vendor/node_modules/Dep/main.js"), "").unwrap();
    fs::write(copy.path().join("vendor/node_modules/dep/main.js"), "stale").unwrap();
    let files: Vec<String> = [
        "packages/a/index.js",
        "apps/web/index.js",
        "apps/api/index.js",
        "tools/x.js",
        "vendor/node_modules/x.js",
        "vendor/node_modules/dep/package.json",
        "vendor/node_modules/Dep/readme.md",
        "vendor/node_modules/Dep/main.js",
    ]
    .map(str::to_owned)
    .into();
    let settled = retained::settle(copy.path(), &files, &records, same).unwrap();
    assert_eq!(
        settled.kept,
        [("apps/web/node_modules".to_owned(), "apps/web/yarn.lock".to_owned())]
    );
    let limitations = settled.limitations().join("\n");
    assert!(limitations.contains("apps/web/node_modules (apps/web/yarn.lock)"), "{limitations}");
    assert!(limitations.contains("tracks files in vendor/node_modules"), "{limitations}");
    for gone in ["node_modules", "apps/api/node_modules", "tools/node_modules"] {
        assert!(fs::symlink_metadata(copy.path().join(gone)).is_err(), "{gone}");
    }
    assert!(elsewhere.path().join("keep").is_dir() && copy.path().join("vendor/node_modules/x.js").is_file());
    assert!(copy.path().join("vendor/node_modules/dep/package.json").is_file());
    assert_eq!(copy.path().join("vendor/node_modules/dep/README.md").is_file(), insensitive);
    assert!(!copy.path().join("vendor/node_modules/Dep/index.js").exists());
    if !insensitive {
        assert!(copy.path().join("vendor/node_modules/Dep/main.js").is_file());
        assert!(!copy.path().join("vendor/node_modules/dep/main.js").exists());
    }
    for gone in [
        "vendor/node_modules/stale",
        "vendor/node_modules/@scope",
        "vendor/node_modules/dep/index.js",
    ] {
        assert!(fs::symlink_metadata(copy.path().join(gone)).is_err(), "{gone}");
    }
    assert_eq!(
        fs::read_to_string(&prepared).unwrap().split_whitespace().collect::<String>(),
        r#"{"steps":{}}"#
    );
    // apps/api's record went with its install. The root's install accounts for the root's node_modules alone.
    retained::installed(Some(&records), &[install("", "same")]).unwrap();
    for modules in ["node_modules", "packages/a/node_modules"] {
        fs::create_dir_all(copy.path().join(modules)).unwrap();
    }
    let settled = retained::settle(copy.path(), &files, &records, same).unwrap();
    let kept: Vec<&str> = settled.kept.iter().map(|(modules, _)| modules.as_str()).collect();
    assert_eq!(kept, ["apps/web/node_modules", "node_modules"]);
    assert!(fs::symlink_metadata(copy.path().join("packages/a/node_modules")).is_err());
    // A matching install in a node_modules the revision tracks part of keeps what it installed there.
    retained::installed(Some(&records), &[install("vendor", "same")]).unwrap();
    fs::create_dir_all(copy.path().join("vendor/node_modules/installed")).unwrap();
    let settled = retained::settle(copy.path(), &files, &records, same).unwrap();
    assert!(settled.kept.iter().any(|(modules, _)| modules == "vendor/node_modules"));
    assert!(copy.path().join("vendor/node_modules/installed").is_dir());
}

/// On Unix a backslash is part of a directory's name: what is removed, and then lent, is the `node_modules` in that
/// directory, never the one a path read with `/` in its place would name.
#[test]
fn a_backslash_in_a_name_never_redirects_removal_or_lending() {
    let (repository, _, copy) = installed();
    let slot = tempfile::tempdir().unwrap();
    let records = crate::environment::Records::new(slot.path().to_path_buf());
    let named = Path::new("a\\b").join("node_modules");
    fs::create_dir_all(repository.path().join(&named).join("left-pad")).unwrap();
    fs::create_dir_all(copy.path().join(&named).join("stale")).unwrap();
    let other = copy.path().join("a").join("b").join("node_modules").join("keep");
    fs::create_dir_all(&other).unwrap();
    let files = ["a\\b/index.js".to_owned()];
    retained::settle(copy.path(), &files, &records, |_, _| false).unwrap();
    assert!(fs::symlink_metadata(copy.path().join(&named)).is_err());
    assert!(other.is_dir());
    let lent = lend(repository.path(), copy.path(), &files, None).unwrap();
    assert!(
        fs::symlink_metadata(copy.path().join(&named).join("left-pad"))
            .unwrap()
            .is_symlink()
    );
    assert!(fs::symlink_metadata(copy.path().join("a").join("b").join("node_modules").join("left-pad")).is_err());
    drop(lent);
}

/// A directory in the revision's own `node_modules` that can't be read fails settling: Node may still load what it
/// holds.
#[test]
fn an_unreadable_directory_in_a_tracked_node_modules_fails() {
    let copy = tempfile::tempdir().unwrap();
    let slot = tempfile::tempdir().unwrap();
    let records = crate::environment::Records::new(slot.path().to_path_buf());
    let package = copy.path().join("node_modules/dep");
    fs::create_dir_all(&package).unwrap();
    fs::write(package.join("package.json"), "{}").unwrap();
    fs::set_permissions(&package, fs::Permissions::from_mode(0o100)).unwrap();
    let files = ["node_modules/dep/package.json".to_owned(), "index.js".to_owned()];
    let settled = retained::settle(copy.path(), &files, &records, |_, _| false);
    fs::set_permissions(&package, fs::Permissions::from_mode(0o700)).unwrap();
    let error = settled.err().expect("settled an unreadable directory");
    assert!(format!("{error:#}").contains("Cannot read"), "{error:#}");
}

/// A `node_modules` the revision tracks under another case is its own where the file system holds it as that one (a
/// case-insensitive one): its tracked files stay.
#[test]
fn a_node_modules_tracked_under_another_case_keeps_its_files() {
    let copy = tempfile::tempdir().unwrap();
    let slot = tempfile::tempdir().unwrap();
    let records = crate::environment::Records::new(slot.path().to_path_buf());
    fs::create_dir_all(copy.path().join("vendor/Node_Modules")).unwrap();
    fs::write(copy.path().join("vendor/Node_Modules/x.js"), "").unwrap();
    if !copy.path().join("vendor/node_modules/x.js").exists() {
        return;
    }
    fs::create_dir_all(copy.path().join("vendor/Node_Modules/stale")).unwrap();
    let files = ["vendor/Node_Modules/x.js".to_owned(), "vendor/index.js".to_owned()];
    let settled = retained::settle(copy.path(), &files, &records, |_, _| false).unwrap();
    assert!(copy.path().join("vendor/Node_Modules/x.js").is_file());
    assert!(!copy.path().join("vendor/Node_Modules/stale").exists());
    assert_eq!(settled.cleared, ["vendor/Node_Modules"]);
}

/// A link inside a stale `node_modules` (a `link:` dependency, say) goes with it, never what it points to.
#[test]
fn a_link_inside_a_stale_node_modules_goes_without_its_target() {
    let copy = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let slot = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("kept.txt"), "").unwrap();
    fs::create_dir_all(copy.path().join("node_modules")).unwrap();
    symlink(outside.path(), copy.path().join("node_modules").join("dep")).unwrap();
    let records = crate::environment::Records::new(slot.path().to_path_buf());
    retained::settle(copy.path(), &["index.js".to_owned()], &records, |_, _| false).unwrap();
    assert!(fs::symlink_metadata(copy.path().join("node_modules")).is_err());
    assert!(outside.path().join("kept.txt").is_file());
}

/// A `node_modules` reached through a link out of the workspace is left alone, and what is outside stays.
#[test]
fn a_node_modules_through_a_linked_ancestor_is_left_alone() {
    let copy = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let slot = tempfile::tempdir().unwrap();
    fs::create_dir_all(outside.path().join("node_modules").join("keep")).unwrap();
    symlink(outside.path(), copy.path().join("a")).unwrap();
    assert!(!within(copy.path(), Path::new("a")));
    let records = crate::environment::Records::new(slot.path().to_path_buf());
    retained::settle(copy.path(), &["a/index.js".to_owned()], &records, |_, _| false).unwrap();
    assert!(outside.path().join("node_modules").join("keep").is_dir());
    assert!(fs::symlink_metadata(copy.path().join("a")).unwrap().is_symlink());
}

/// A matching install inside a package of a `node_modules` the revision tracks files in is kept, not cleared with what
/// earlier runs left there.
#[test]
fn a_kept_install_inside_a_tracked_package_stays() {
    let copy = tempfile::tempdir().unwrap();
    let slot = tempfile::tempdir().unwrap();
    let records = crate::environment::Records::new(slot.path().to_path_buf());
    let package = copy.path().join("vendor/node_modules/pkg");
    fs::create_dir_all(package.join("node_modules/dep")).unwrap();
    fs::create_dir_all(copy.path().join("vendor/node_modules/stale")).unwrap();
    fs::write(package.join("index.js"), "").unwrap();
    let install = retained::Install {
        directory: "vendor/node_modules/pkg".to_owned(),
        lockfile: "vendor/node_modules/pkg/package-lock.json".to_owned(),
        blob: "same".to_owned(),
    };
    retained::installed(Some(&records), &[install]).unwrap();
    let files = ["vendor/node_modules/pkg/index.js".to_owned()];
    let settled = retained::settle(copy.path(), &files, &records, |_, blob| blob == "same").unwrap();
    assert!(package.join("node_modules/dep").is_dir() && package.join("index.js").is_file());
    assert!(!copy.path().join("vendor/node_modules/stale").exists());
    let kept: Vec<&str> = settled.kept.iter().map(|(modules, _)| modules.as_str()).collect();
    assert_eq!(kept, ["vendor/node_modules/pkg/node_modules"]);
}

/// A kept install is told by identity, not spelling: on a case-insensitive file system, a tracked package's install
/// found as `node_modules` and listed as `Node_Modules` is the same, and stays.
#[test]
fn a_kept_install_spelled_another_way_stays() {
    let copy = tempfile::tempdir().unwrap();
    let slot = tempfile::tempdir().unwrap();
    let records = crate::environment::Records::new(slot.path().to_path_buf());
    let package = copy.path().join("vendor/node_modules/pkg");
    fs::create_dir_all(package.join("Node_Modules/dep")).unwrap();
    if !package.join("node_modules").exists() {
        return;
    }
    fs::write(package.join("index.js"), "").unwrap();
    let install = retained::Install {
        directory: "vendor/node_modules/pkg".to_owned(),
        lockfile: "vendor/node_modules/pkg/package-lock.json".to_owned(),
        blob: "same".to_owned(),
    };
    retained::installed(Some(&records), &[install]).unwrap();
    let files = ["vendor/node_modules/pkg/index.js".to_owned()];
    let settled = retained::settle(copy.path(), &files, &records, |_, blob| blob == "same").unwrap();
    assert!(package.join("Node_Modules/dep").is_dir());
    assert_eq!(settled.kept.len(), 1);
}
