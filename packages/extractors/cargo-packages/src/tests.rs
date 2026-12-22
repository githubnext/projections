use super::*;
use projections_extractor_sdk::{canonical, percent};
use std::path::Path;

fn pkg(name: &str, version: &str, source: &str) -> Package {
    Package {
        name: name.into(),
        version: version.into(),
        source: source.into(),
        ..Package::default()
    }
}

fn local(name: &str, place: &str) -> Package {
    Package {
        name: name.into(),
        version: "0.1.0".into(),
        source: "local".into(),
        place: place.into(),
        ..Package::default()
    }
}

#[test]
fn ids_leave_out_git_revisions_and_keep_the_compatible_line_whatever_else_resolved() {
    let crates = "registry+https://github.com/rust-lang/crates.io-index";
    let ids = package_ids(&[
        pkg("serde", "1.0.200", crates),
        pkg("syn", "1.0.109", crates),
        pkg("syn", "2.0.60", crates),
        pkg("rand", "0.8.5", crates),
        pkg("rand", "0.9.0", crates),
        pkg("tool", "0.1.0", "git+https://github.com/o/tool?rev=abc#0123456789"),
        pkg("app", "0.1.0", "local"),
    ])
    .unwrap();
    let registry = percent(crates);
    assert_eq!(
        ids,
        [
            format!("cargo:serde:{registry}@1"),
            format!("cargo:syn:{registry}@1"),
            format!("cargo:syn:{registry}@2"),
            format!("cargo:rand:{registry}@0.8"),
            format!("cargo:rand:{registry}@0.9"),
            format!("cargo:tool:{}@0.1", percent("git+https://github.com/o/tool")),
            "cargo:app:local".to_owned(),
        ]
    );
    // A compatible update keeps the ID, and so does a second line appearing or going.
    assert_eq!(package_ids(&[pkg("serde", "1.0.210", crates)]).unwrap()[0], ids[0]);
    assert_eq!(package_ids(&[pkg("syn", "2.0.61", crates)]).unwrap()[0], ids[2]);
    assert_eq!(package_ids(&[pkg("rand", "0.8.5", crates)]).unwrap()[0], ids[3]);
    let same_line = package_ids(&[
        pkg("x", "1.0.0", "git+https://e/x?rev=1#1"),
        pkg("x", "1.2.0", "git+https://e/x?rev=2#2"),
    ])
    .unwrap();
    assert!(same_line[0].ends_with("@1.0.0") && same_line[1].ends_with("@1.2.0"));
    assert!(
        package_ids(&[
            pkg("x", "1.0.0", "git+https://e/x?rev=1#1"),
            pkg("x", "1.0.0", "git+https://e/x?rev=2#2"),
        ])
        .is_err()
    );
}

#[test]
fn a_git_sources_credentials_are_in_neither_its_id_nor_its_data() {
    let scratch = tempfile::tempdir().unwrap();
    let source = "git+https://x-access-token:canary-cargo-token@example.test/o/tool?rev=1#0123456789";
    let id = format!("{source}#tool@0.1.0");
    let metadata = json!({
        "version": 1,
        "workspace_root": "/checkout",
        "workspace_members": [],
        "packages": [{"id": id, "name": "tool", "version": "0.1.0", "source": source}],
        "resolve": {"nodes": [{"id": id, "deps": []}]}
    });
    std::fs::write(scratch.path().join("metadata.json"), metadata.to_string()).unwrap();
    let definition = json!({"id": "deps", "extractor": "cargo-dependencies", "inputs": {"metadataPath": "metadata.json"}});
    let cx = projections_extractor_sdk::testing::context(scratch.path(), definition);
    let extraction = extract(&cx, defaults).unwrap();
    assert!(!extraction.to_string().contains("canary-cargo-token"), "{extraction}");
    let entity = &extraction["entities"][0];
    assert_eq!(entity["data"]["source"], "git+https://example.test/o/tool?rev=1#0123456789");
    assert_eq!(
        entity["id"],
        format!("cargo:tool:{}@0.1", percent("git+https://example.test/o/tool"))
    );
}

#[test]
fn copies_whose_sources_differ_only_in_credentials_are_one_package() {
    let scratch = tempfile::tempdir().unwrap();
    let source = |token: &str| format!("git+https://{token}@example.test/o/tool?rev=1#0123456789");
    let (one, two) = (
        format!("{}#tool@0.1.0", source("canary-one")),
        format!("{}#tool@0.1.0", source("canary-two")),
    );
    let metadata = json!({
        "version": 1,
        "workspace_root": "/checkout",
        "workspace_members": ["path+file:///checkout#app@0.1.0"],
        "packages": [
            {"id": "path+file:///checkout#app@0.1.0", "name": "app", "version": "0.1.0", "source": null, "manifest_path": "/checkout/Cargo.toml"},
            {"id": one, "name": "tool", "version": "0.1.0", "source": source("canary-one")},
            {"id": two, "name": "tool", "version": "0.1.0", "source": source("canary-two")}
        ],
        "resolve": {"nodes": [
            {"id": "path+file:///checkout#app@0.1.0", "deps": [
                {"name": "tool", "pkg": one, "dep_kinds": [{"kind": null, "target": null}]},
                {"name": "tool", "pkg": two, "dep_kinds": [{"kind": "dev", "target": null}]}
            ]},
            {"id": one, "deps": []},
            {"id": two, "deps": []}
        ]}
    });
    std::fs::write(scratch.path().join("metadata.json"), metadata.to_string()).unwrap();
    let definition = json!({"id": "deps", "extractor": "cargo-dependencies", "inputs": {"metadataPath": "metadata.json"}});
    let cx = projections_extractor_sdk::testing::context(scratch.path(), definition);
    let extraction = extract(&cx, defaults).unwrap();
    assert!(!extraction.to_string().contains("canary-"), "{extraction}");
    let tool = format!("cargo:tool:{}@0.1", percent("git+https://example.test/o/tool"));
    let entities: Vec<&str> = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap())
        .collect();
    assert_eq!(entities, ["cargo:app:local", tool.as_str()]);
    let edges = extraction["relationships"].as_array().unwrap();
    assert!(
        edges.len() == 1 && edges.iter().all(|edge| edge["to"] == tool.as_str()),
        "{edges:?}"
    );
    // The one dependency both of Cargo's names make keeps the kinds of each.
    assert_eq!(
        edges[0]["data"]["kinds"],
        json!([{"kind": "dev", "target": null}, {"kind": "normal", "target": null}])
    );
}

#[test]
fn local_packages_sharing_a_name_are_told_apart_by_their_directory() {
    let ids = package_ids(&[local("util", "crates/a/util"), local("util", "crates/b/util"), local("app", ".")]).unwrap();
    assert_eq!(
        ids,
        [
            "cargo:util:local@crates%2Fa%2Futil",
            "cargo:util:local@crates%2Fb%2Futil",
            "cargo:app:local"
        ]
    );
    assert_eq!(workspace_relative("/w", Path::new("/w/crates/a")), "crates/a");
    assert_eq!(workspace_relative("/w", Path::new("/w")), ".");
    assert_eq!(workspace_relative("/w/ws", Path::new("/w/vendor/x")), "../vendor/x");
}

/// Runs the extractor on `root` holding `files` with a stand-in Cargo of `version`,
/// returning the lockfile Cargo was pointed at, if any, as it was when Cargo ran.
/// With `update`, the stand-in updates that lockfile, as Cargo updates a stale one.
fn lockfile_seen(root: &Path, files: &[&str], version: &str, update: bool) -> (Option<Option<String>>, Value) {
    let seen = std::sync::Arc::new(std::sync::Mutex::new(None));
    let recorded = seen.clone();
    let (workspace, version) = (root.to_string_lossy().into_owned(), version.to_owned());
    let cx = projections_extractor_sdk::testing::trusted(root, json!({"id": "deps", "extractor": "cargo-dependencies"}))
        .with_files(files.iter().map(|file| (*file).to_owned()).collect())
        .with_tools(move |call| {
            let stdout = match call.argv[1].as_str() {
                "--version" => version.clone(),
                "locate-project" => json!({"root": format!("{workspace}/Cargo.toml")}).to_string(),
                _ => {
                    let setting = call
                        .argv
                        .iter()
                        .find_map(|argument| argument.strip_prefix("resolver.lockfile-path="));
                    let lockfile = setting.map(|setting| serde_json::from_str::<String>(setting).unwrap());
                    *recorded.lock().unwrap() = Some(
                        lockfile
                            .as_ref()
                            .map(|lockfile| std::fs::read_to_string(lockfile).unwrap_or_else(|_| "absent".into())),
                    );
                    if update {
                        let target = lockfile.map_or_else(|| Path::new(&workspace).join("Cargo.lock"), std::path::PathBuf::from);
                        std::fs::write(target, "# updated\n").unwrap();
                    }
                    json!({"version": 1, "workspace_root": workspace, "packages": [], "workspace_members": [], "resolve": {"nodes": []}})
                        .to_string()
                }
            };
            Ok(projections_extractor_sdk::Output {
                stdout,
                stderr: String::new(),
            })
        });
    let extraction = extract(&cx, defaults).unwrap();
    let seen = seen.lock().unwrap().clone();
    (seen, extraction)
}

#[test]
fn cargo_reads_only_the_lockfile_the_revision_holds() {
    let scratch = tempfile::tempdir().unwrap();
    let root = canonical(scratch.path()).unwrap();
    std::fs::write(root.join("Cargo.toml"), "[package]\nname = \"fixture\"\n").unwrap();
    std::fs::write(root.join("Cargo.lock"), "# locked\n").unwrap();
    let limitations = |extraction: &Value| extraction["metadata"]["limitations"].to_string();
    // A tracked lockfile: Cargo 1.97 resolves against a copy of it, so the checkout is never written.
    let (seen, extraction) = lockfile_seen(&root, &["Cargo.lock", "Cargo.toml"], "cargo 1.97.1 (c980f4866 2026-06-30)", false);
    assert_eq!(seen, Some(Some("# locked\n".into())));
    assert!(!limitations(&extraction).contains("registry"), "{extraction}");
    // One Git ignores (a developer's, or an earlier extraction's): Cargo resolves without it.
    let (seen, extraction) = lockfile_seen(&root, &["Cargo.toml"], "cargo 1.97.1 (c980f4866 2026-06-30)", false);
    assert_eq!(seen, Some(Some("absent".into())));
    assert!(limitations(&extraction).contains("has no Cargo.lock"), "{extraction}");
    assert_eq!(std::fs::read_to_string(root.join("Cargo.lock")).unwrap(), "# locked\n");
    // A stale one: Cargo updates the copy, and the extraction says the registry chose the versions it had to.
    let (_, extraction) = lockfile_seen(&root, &["Cargo.lock", "Cargo.toml"], "cargo 1.97.1 (c980f4866 2026-06-30)", true);
    assert!(limitations(&extraction).contains("doesn't match its manifests"), "{extraction}");
    assert_eq!(std::fs::read_to_string(root.join("Cargo.lock")).unwrap(), "# locked\n");
    // An older Cargo reads the workspace's own: a tracked one is the revision's...
    let (seen, extraction) = lockfile_seen(&root, &["Cargo.lock", "Cargo.toml"], "cargo 1.96.0 (0 2026-05-01)", false);
    assert_eq!(seen, Some(None));
    assert!(root.join("Cargo.lock").exists());
    assert!(!limitations(&extraction).contains("doesn't match"), "{extraction}");
    // ...which, stale, it updates, and the extraction says so.
    let (_, extraction) = lockfile_seen(&root, &["Cargo.lock", "Cargo.toml"], "cargo 1.96.0 (0 2026-05-01)", true);
    assert!(limitations(&extraction).contains("doesn't match its manifests"), "{extraction}");
    // ...and an ignored one in a copy Projections owns is left over, so it's removed first.
    let (seen, extraction) = lockfile_seen(&root, &["Cargo.toml"], "cargo 1.96.0 (0 2026-05-01)", false);
    assert_eq!(seen, Some(None));
    assert!(!root.join("Cargo.lock").exists());
    assert!(limitations(&extraction).contains("has no Cargo.lock"), "{extraction}");
    assert_eq!(resolve::cargo_release("cargo 1.100.0-nightly (abc 2027-01-01)"), Some((1, 100)));
}

#[test]
fn cargo_never_installs_a_toolchain_and_a_missing_one_says_how_to_install_it() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../target/cargo-dependencies-unit-tests")
        .join(std::process::id().to_string());
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("Cargo.toml"), "[package]\nname = \"fixture\"\n").unwrap();
    let root = root.canonicalize().unwrap();
    let seen = std::sync::Arc::new(std::sync::Mutex::new(None));
    let recorded = seen.clone();
    let cx = projections_extractor_sdk::testing::trusted(&root, json!({"id": "deps", "extractor": "cargo-dependencies"})).with_tools(
        move |call| {
            *recorded.lock().unwrap() = call.environment.get("RUSTUP_AUTO_INSTALL").cloned();
            anyhow::bail!("error: toolchain '1.90.0-x86_64-unknown-linux-gnu' is not installed")
        },
    );
    let error = extract(&cx, defaults).unwrap_err();
    assert_eq!(seen.lock().unwrap().as_deref(), Some("0"));
    // The summary is the built-in's own words; what Cargo said is its first error.
    let failed = projections_extractor_sdk::Failed::summarized(&error, projections_extractor_sdk::Summaries::Sdk);
    assert_eq!(failed.summary, crate::constants::TOOLCHAIN_ADVICE);
    let first = failed.first.unwrap().message;
    assert!(first.contains("is not installed"), "{first}");
    let _ = std::fs::remove_dir_all(&root);
}
