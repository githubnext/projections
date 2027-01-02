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
        limitations[0].english().contains("node_modules (") && limitations[0].english().contains("Developer Mode"),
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
    let says = |text: &str| limitations.iter().any(|limitation| limitation.english().contains(text));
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
    let limitations = settled.limitations().iter().map(Limitation::english).collect::<Vec<_>>().join("\n");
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
    // a/b/node_modules is an install the run keeps.
    let other = copy.path().join("a").join("b").join("node_modules").join("keep");
    fs::create_dir_all(&other).unwrap();
    let install = retained::Install {
        directory: "a/b".to_owned(),
        lockfile: "a/b/package-lock.json".to_owned(),
        blob: "same".to_owned(),
    };
    retained::installed(Some(&records), &[install]).unwrap();
    let files = ["a\\b/index.js".to_owned(), "a/b/index.js".to_owned()];
    retained::settle(copy.path(), &files, &records, |lockfile, _| lockfile == "a/b/package-lock.json").unwrap();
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

/// A working tree with `node_modules/{left-pad, x.js, @scope/a, @scope/b, @other/c}` installed, canonical, and a copy
/// of a commit that tracks `node_modules/x.js` and `node_modules/@scope/b/index.js`, holding nothing else there.
fn partly_tracked() -> (tempfile::TempDir, PathBuf, tempfile::TempDir, Vec<String>) {
    let (repository, modules, copy) = installed();
    for package in ["@scope/a", "@scope/b", "@other/c"] {
        fs::create_dir_all(modules.join(package)).unwrap();
    }
    fs::write(modules.join("x.js"), "working tree").unwrap();
    fs::create_dir_all(copy.path().join("node_modules/@scope/b")).unwrap();
    fs::write(copy.path().join("node_modules/x.js"), "tracked").unwrap();
    fs::write(copy.path().join("node_modules/@scope/b/index.js"), "tracked").unwrap();
    let files = ["index.js", "node_modules/x.js", "node_modules/@scope/b/index.js"]
        .map(str::to_owned)
        .into();
    (repository, modules, copy, files)
}

/// Where the commit tracks files in a `node_modules`, the working tree's entries it lacks are lent beside them, one
/// link each, never in place of a tracked one; the run says so, and removes only what it added.
#[test]
fn a_node_modules_the_commit_partly_tracks_is_lent_beside_its_files() {
    let (repository, modules, copy, files) = partly_tracked();
    let lent_modules = copy.path().join("node_modules");
    let lent = lend(repository.path(), copy.path(), &files, None).unwrap();
    assert_eq!(fs::read_link(lent_modules.join("left-pad")).unwrap(), modules.join("left-pad"));
    // In the scope directory the commit tracks, beside its package; in one it doesn't, a directory lending made.
    assert_eq!(fs::read_link(lent_modules.join("@scope/a")).unwrap(), modules.join("@scope/a"));
    assert!(!fs::symlink_metadata(lent_modules.join("@scope/b")).unwrap().is_symlink());
    assert!(!fs::symlink_metadata(lent_modules.join("@other")).unwrap().is_symlink());
    assert_eq!(fs::read_link(lent_modules.join("@other/c")).unwrap(), modules.join("@other/c"));
    assert_eq!(fs::read_to_string(lent_modules.join("x.js")).unwrap(), "tracked");
    assert!(lent.lent());
    let limitations = lent.limitations().iter().map(Limitation::english).collect::<Vec<_>>().join("\n");
    assert!(
        limitations.contains("This commit tracks files in node_modules, so the working tree's installed packages were lent beside them."),
        "{limitations}"
    );
    assert!(limitations.contains("(node_modules/@scope/b, node_modules/x.js)"), "{limitations}");
    drop(lent);
    for gone in ["left-pad", "@scope/a", "@other"] {
        assert!(fs::symlink_metadata(lent_modules.join(gone)).is_err(), "{gone}");
    }
    assert_eq!(fs::read_to_string(lent_modules.join("x.js")).unwrap(), "tracked");
    assert!(lent_modules.join("@scope/b/index.js").is_file());
    for kept in ["left-pad", "@scope/a", "@other/c"] {
        assert!(modules.join(kept).is_dir(), "{kept}");
    }
    assert_eq!(fs::read_to_string(modules.join("x.js")).unwrap(), "working tree");
}

/// What an interrupted run added beside tracked files is recorded and reclaimed with the next lease, link by link,
/// leaving the commit's own files and what the links pointed to.
#[test]
fn links_lent_beside_tracked_files_are_reclaimed_one_by_one() {
    let (repository, modules, copy, files) = partly_tracked();
    let slot = tempfile::tempdir().unwrap();
    let record = slot.path().join("lent.json");
    std::mem::forget(lend(repository.path(), copy.path(), &files, Some(&record)).unwrap());
    let lent_modules = copy.path().join("node_modules");
    assert!(fs::symlink_metadata(lent_modules.join("left-pad")).unwrap().is_symlink());
    reclaim(&record).unwrap();
    assert!(!record.exists());
    for gone in ["left-pad", "@scope/a", "@other"] {
        assert!(fs::symlink_metadata(lent_modules.join(gone)).is_err(), "{gone}");
    }
    assert_eq!(fs::read_to_string(lent_modules.join("x.js")).unwrap(), "tracked");
    assert!(lent_modules.join("@scope/b/index.js").is_file());
    assert!(modules.join("left-pad").is_dir() && modules.join("@scope/a").is_dir());
}

/// A link lent beside tracked files that is no longer the one lending made (replaced by a directory, pointed
/// elsewhere) is left alone, and a leased workspace keeps it recorded and isn't used.
#[test]
fn a_replaced_link_beside_tracked_files_is_left_alone() {
    let (repository, _, copy, files) = partly_tracked();
    let slot = tempfile::tempdir().unwrap();
    let record = slot.path().join("lent.json");
    let elsewhere = tempfile::tempdir().unwrap();
    fs::write(elsewhere.path().join("kept.txt"), "").unwrap();
    let lent = lend(repository.path(), copy.path(), &files, Some(&record)).unwrap();
    let lent_modules = copy.path().join("node_modules");
    fs::remove_file(lent_modules.join("left-pad")).unwrap();
    fs::create_dir(lent_modules.join("left-pad")).unwrap();
    fs::write(lent_modules.join("left-pad/index.js"), "").unwrap();
    fs::remove_file(lent_modules.join("@scope/a")).unwrap();
    symlink(elsewhere.path(), lent_modules.join("@scope/a")).unwrap();
    drop(lent);
    assert!(lent_modules.join("left-pad/index.js").is_file());
    assert_eq!(fs::read_link(lent_modules.join("@scope/a")).unwrap(), elsewhere.path());
    assert!(elsewhere.path().join("kept.txt").is_file());
    let error = reclaim(&record).unwrap_err();
    assert!(format!("{error:#}").contains("projections workspace clean"), "{error:#}");
    assert!(record.exists());
}

/// Links to the same targets as the ones lent, `left-pad` and `@scope/a`, in `directory`: what removing by target
/// alone would take for lending's own.
fn same_targets(modules: &Path, directory: &Path) {
    fs::create_dir_all(directory.join("@scope")).unwrap();
    symlink(modules.join("left-pad"), directory.join("left-pad")).unwrap();
    symlink(modules.join("@scope/a"), directory.join("@scope/a")).unwrap();
}

/// Removing links lent beside tracked files never follows a link: when the `node_modules` holding them is swapped for
/// a link to another directory holding links of the same names to the same targets, those stay.
#[test]
fn links_beside_tracked_files_are_never_removed_through_a_changed_directory() {
    let (repository, modules, copy, files) = partly_tracked();
    let slot = tempfile::tempdir().unwrap();
    let record = slot.path().join("lent.json");
    let elsewhere = tempfile::tempdir().unwrap();
    let decoy = elsewhere.path().join("node_modules");
    same_targets(&modules, &decoy);
    let lent = lend(repository.path(), copy.path(), &files, Some(&record)).unwrap();
    let lent_modules = copy.path().join("node_modules");
    fs::rename(&lent_modules, copy.path().join("moved")).unwrap();
    symlink(&decoy, &lent_modules).unwrap();
    drop(lent);
    assert!(fs::symlink_metadata(decoy.join("left-pad")).unwrap().is_symlink());
    assert!(fs::symlink_metadata(decoy.join("@scope/a")).unwrap().is_symlink());
    assert!(reclaim(&record).is_err());
}

/// Nor through a real directory that replaced the one lent into: a fresh `node_modules` holding links of the same names
/// to the same targets isn't the directory the links were made in, so they stay.
#[test]
fn links_beside_tracked_files_are_never_removed_from_a_replaced_directory() {
    let (repository, modules, copy, files) = partly_tracked();
    let slot = tempfile::tempdir().unwrap();
    let record = slot.path().join("lent.json");
    let lent = lend(repository.path(), copy.path(), &files, Some(&record)).unwrap();
    let lent_modules = copy.path().join("node_modules");
    fs::rename(&lent_modules, copy.path().join("moved")).unwrap();
    same_targets(&modules, &lent_modules);
    drop(lent);
    assert!(fs::symlink_metadata(lent_modules.join("left-pad")).unwrap().is_symlink());
    assert!(fs::symlink_metadata(lent_modules.join("@scope/a")).unwrap().is_symlink());
    assert!(reclaim(&record).is_err());
}

/// A `node_modules` that holds anything the commit doesn't track is an install's, which wins: nothing is lent into it.
#[test]
fn nothing_is_lent_beside_an_install() {
    let (repository, _, copy, files) = partly_tracked();
    fs::create_dir_all(copy.path().join("node_modules/installed")).unwrap();
    let lent = lend(repository.path(), copy.path(), &files, None).unwrap();
    assert!(!lent.lent() && lent.limitations().is_empty());
    assert!(fs::symlink_metadata(copy.path().join("node_modules/left-pad")).is_err());
}

/// A `node_modules` in a directory the revision tracks nothing in (generated output beside a tracked module that
/// imports it) is stale too, found without following a link out of the workspace or into `.git`. An install the run
/// could use, left where a sparse checkout no longer holds its files, stays.
#[test]
fn a_node_modules_under_an_ignored_directory_is_stale() {
    let copy = tempfile::tempdir().unwrap();
    let slot = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let records = crate::environment::Records::new(slot.path().to_path_buf());
    fs::create_dir_all(copy.path().join("dist/node_modules/dep")).unwrap();
    fs::write(copy.path().join("dist/generated.js"), "").unwrap();
    fs::create_dir_all(copy.path().join("src/build/out/node_modules/dep")).unwrap();
    fs::create_dir_all(copy.path().join("cache")).unwrap();
    symlink(outside.path(), copy.path().join("cache/node_modules")).unwrap();
    fs::create_dir_all(outside.path().join("node_modules/keep")).unwrap();
    symlink(outside.path(), copy.path().join("linked")).unwrap();
    fs::create_dir_all(copy.path().join(".git/node_modules/keep")).unwrap();
    fs::create_dir_all(copy.path().join("apps/other/node_modules/dep")).unwrap();
    let install = retained::Install {
        // Recorded as the file system may spell it another way.
        directory: if copy.path().join("Apps").exists() {
            "Apps/Other"
        } else {
            "apps/other"
        }
        .to_owned(),
        lockfile: "apps/other/package-lock.json".to_owned(),
        blob: "same".to_owned(),
    };
    retained::installed(Some(&records), &[install]).unwrap();
    // Another spelling of node_modules, which a case-insensitive file system holds as the one Node reads.
    fs::create_dir_all(copy.path().join("out/Node_Modules/dep")).unwrap();
    let insensitive = copy.path().join("out/node_modules/dep").exists();
    let files = ["index.js".to_owned(), "src/index.js".to_owned()];
    let settled = retained::settle(copy.path(), &files, &records, |_, blob| blob == "same").unwrap();
    assert!(copy.path().join("apps/other/node_modules/dep").is_dir());
    // It is the workspace's own, and the run says so.
    assert_eq!(
        settled.kept,
        [("apps/other/node_modules".to_owned(), "apps/other/package-lock.json".to_owned())]
    );
    assert_eq!(copy.path().join("out/Node_Modules/dep").is_dir(), !insensitive);
    for gone in ["dist/node_modules", "src/build/out/node_modules", "cache/node_modules"] {
        assert!(fs::symlink_metadata(copy.path().join(gone)).is_err(), "{gone}");
    }
    assert!(copy.path().join("dist/generated.js").is_file());
    assert!(outside.path().join("node_modules/keep").is_dir());
    assert!(copy.path().join(".git/node_modules/keep").is_dir());
}

/// Removing a stale install never goes past another file system mounted in it (a bind mount, which looks like a real
/// directory): it fails before anything is removed.
#[test]
fn removal_stops_at_another_file_system() {
    let copy = tempfile::tempdir().unwrap();
    let stale = copy.path().join("node_modules");
    fs::create_dir_all(stale.join("dep/inner")).unwrap();
    fs::write(stale.join("dep/inner/index.js"), "").unwrap();
    let device = cleanup::device(copy.path()).unwrap();
    // As if `node_modules` itself were mounted from elsewhere: the workspace is on another device than it.
    let error = cleanup::remove_entry(&stale, Some(device.wrapping_add(1))).unwrap_err();
    assert!(error.to_string().contains("another file system"), "{error}");
    assert!(stale.join("dep/inner/index.js").is_file());
    assert_eq!(mounts::mounted(&stale, Some(device)).unwrap(), None);
    cleanup::remove_entry(&stale, Some(device)).unwrap();
    assert!(fs::symlink_metadata(&stale).is_err());
}

/// A mount point `/proc/self/mountinfo` lists with its spaces escaped reads back as the directory it is.
#[test]
fn a_listed_mount_point_reads_back_unescaped() {
    assert_eq!(mounts::unescaped(br"/work/my\040repo/node_modules"), b"/work/my repo/node_modules");
    assert_eq!(mounts::unescaped(br"/a\134b"), br"/a\b");
    assert_eq!(mounts::unescaped(br"/plain\0x"), br"/plain\0x");
    // Not UTF-8: read back as the bytes it is.
    assert_eq!(mounts::unescaped(br"/caf\351"), b"/caf\xe9");
}

/// Discovery never walks into another repository (a submodule or nested checkout, with a `.git` file or directory),
/// whose tracked files the revision doesn't list, and tells a directory the revision tracks files in by identity, so a
/// case-insensitive file system's other spelling of it isn't taken for an ignored one.
#[test]
fn discovery_leaves_nested_repositories_and_tracked_directories_spelled_another_way() {
    let copy = tempfile::tempdir().unwrap();
    let slot = tempfile::tempdir().unwrap();
    let records = crate::environment::Records::new(slot.path().to_path_buf());
    for nested in ["vendor/sub", "tools/checkout"] {
        fs::create_dir_all(copy.path().join(nested).join("node_modules/dep")).unwrap();
    }
    fs::write(copy.path().join("vendor/sub/.git"), "gitdir: ../../.git/modules/sub").unwrap();
    // A link to a checkout is a link: it goes, and the checkout stays.
    let checkout = tempfile::tempdir().unwrap();
    fs::create_dir_all(checkout.path().join(".git")).unwrap();
    fs::write(checkout.path().join("work.js"), "").unwrap();
    fs::create_dir_all(copy.path().join("gen")).unwrap();
    symlink(checkout.path(), copy.path().join("gen/node_modules")).unwrap();
    fs::create_dir_all(copy.path().join("tools/checkout/.git")).unwrap();
    // The revision tracks app/node_modules/vendor.js; the file system spells its directory App.
    fs::create_dir_all(copy.path().join("App/node_modules")).unwrap();
    fs::write(copy.path().join("App/node_modules/vendor.js"), "").unwrap();
    let insensitive = copy.path().join("app/node_modules/vendor.js").exists();
    let mut files = vec!["index.js".to_owned()];
    if insensitive {
        files.push("app/node_modules/vendor.js".to_owned());
    }
    retained::settle(copy.path(), &files, &records, |_, _| false).unwrap();
    assert!(copy.path().join("vendor/sub/node_modules/dep").is_dir());
    assert!(copy.path().join("tools/checkout/node_modules/dep").is_dir());
    assert!(fs::symlink_metadata(copy.path().join("gen/node_modules")).is_err());
    assert!(checkout.path().join("work.js").is_file());
    assert_eq!(copy.path().join("App/node_modules/vendor.js").is_file(), insensitive);
}

/// A workspace package the commit's own entry stands in for still counts as linked source: an installed package the
/// working tree's `node_modules` holds may import it from there.
#[test]
fn a_workspace_package_the_commit_vendors_still_counts_as_linked_source() {
    let (repository, modules, copy, mut files) = partly_tracked();
    let root = fs::canonicalize(repository.path()).unwrap();
    fs::create_dir_all(root.join("packages/model")).unwrap();
    symlink("../packages/model", modules.join("model")).unwrap();
    fs::create_dir_all(copy.path().join("node_modules/model")).unwrap();
    fs::write(copy.path().join("node_modules/model/index.js"), "tracked").unwrap();
    files.push("node_modules/model/index.js".to_owned());
    let lent = lend(repository.path(), copy.path(), &files, None).unwrap();
    assert!(!fs::symlink_metadata(copy.path().join("node_modules/model")).unwrap().is_symlink());
    // No lockfile says whether an installed package imports it, so one may.
    assert_eq!(lent.linked_source(|_| false), ["model → packages/model"]);
}

/// A workspace package whose link couldn't be made still counts as linked source: an installed package in the working
/// tree's `node_modules` may import it from there.
#[test]
fn a_workspace_package_that_could_not_be_linked_still_counts_as_linked_source() {
    let (repository, modules, copy, files) = partly_tracked();
    let root = fs::canonicalize(repository.path()).unwrap();
    fs::create_dir_all(root.join("packages/model")).unwrap();
    symlink("../../packages/model", modules.join("@scope/model")).unwrap();
    // The scope directory the commit tracks can't be written.
    let scope = copy.path().join("node_modules/@scope");
    fs::set_permissions(&scope, fs::Permissions::from_mode(0o500)).unwrap();
    let lent = lend(repository.path(), copy.path(), &files, None).unwrap();
    fs::set_permissions(&scope, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(fs::symlink_metadata(scope.join("model")).is_err());
    assert_eq!(lent.linked_source(|_| false), ["@scope/model → packages/model"]);
}

/// A stale `node_modules` that is, or holds, another repository's checkout (a package cloned into place) isn't removed,
/// its work with it: settling fails, as Node would still load it.
#[test]
fn a_checkout_in_a_stale_node_modules_stops_its_removal() {
    for checkout in ["dist/node_modules/dep", "dist/node_modules"] {
        let copy = tempfile::tempdir().unwrap();
        let slot = tempfile::tempdir().unwrap();
        let records = crate::environment::Records::new(slot.path().to_path_buf());
        let checkout = copy.path().join(checkout);
        fs::create_dir_all(checkout.join(".git")).unwrap();
        fs::write(checkout.join("work.js"), "").unwrap();
        let error = retained::settle(copy.path(), &["index.js".to_owned()], &records, |_, _| false)
            .err()
            .expect("removed a checkout");
        assert!(format!("{error:#}").contains("another repository's checkout"), "{error:#}");
        assert!(checkout.join("work.js").is_file());
    }
}

/// A package of a tracked `node_modules` that is another repository's checkout (cloned into place, a submodule) fails
/// settling rather than lose what the revision doesn't track in it: its `.git` and its work.
#[test]
fn a_checkout_in_a_tracked_node_modules_stops_settling() {
    let copy = tempfile::tempdir().unwrap();
    let slot = tempfile::tempdir().unwrap();
    let records = crate::environment::Records::new(slot.path().to_path_buf());
    let package = copy.path().join("node_modules/dep");
    fs::create_dir_all(package.join(".git")).unwrap();
    fs::write(package.join("index.js"), "").unwrap();
    fs::write(package.join("work.js"), "").unwrap();
    let files = ["node_modules/dep/index.js".to_owned(), "index.js".to_owned()];
    let error = retained::settle(copy.path(), &files, &records, |_, _| false)
        .err()
        .expect("settled a checkout");
    assert!(format!("{error:#}").contains("projections workspace clean"), "{error:#}");
    assert!(package.join("work.js").is_file() && package.join(".git").is_dir());
}

/// `/proc/self/mountinfo`'s mount points are each line's fifth field, unescaped, and one holds a path only component by
/// component.
#[test]
fn mountinfo_names_its_mount_points_and_they_hold_whole_components() {
    let listed = b"22 1 8:1 / / rw,relatime shared:1 - ext4 /dev/sda1 rw\n\
36 22 8:1 /src /work/my\\040repo/node_modules rw,relatime shared:2 - ext4 /dev/sda1 rw\n";
    let points = mounts::listed_points(listed);
    assert_eq!(points, [PathBuf::from("/"), PathBuf::from("/work/my repo/node_modules")]);
    let within = |path: &str| mounts::point_within(points.clone(), Path::new(path));
    assert_eq!(within("/work/my repo"), Some(PathBuf::from("/work/my repo/node_modules")));
    assert_eq!(
        within("/work/my repo/node_modules"),
        Some(PathBuf::from("/work/my repo/node_modules"))
    );
    assert_eq!(within("/work/my"), None);
    assert_eq!(within("/work/my repo/node"), None);
}
