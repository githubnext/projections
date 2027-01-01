//! django-migrations reads a commit from Git objects, with nothing on disk, as the runner gives a built-in that declares
//! `access: files` a commit (`repository.mode` `git-objects`), such as a pull request's base: its extraction is the one it
//! writes for the same files in a directory, pinned in `tests/fixtures/goldens`.
#![allow(
    clippy::disallowed_methods,
    reason = "tests start their fixtures' programs directly; extractors start theirs through Context::tool"
)]

use projections_extractor_django_migrations::{ID, collect};
use projections_extractor_sdk::{Context, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures")
}

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to.join(entry.file_name()));
        } else {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

/// A fresh directory under the workspace's target directory.
fn scratch(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../target/django-migrations-git-objects")
        .join(format!("{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    projections_extractor_sdk::canonical(&root).unwrap()
}

/// A repository whose one commit holds `fixture` at `directory`, and its tree. Its working tree is then emptied, so
/// nothing could be read from disk.
fn committed(name: &str, fixture: &Path, directory: &str) -> (PathBuf, String) {
    let root = scratch(name);
    git(&root, &["init", "-q"]);
    copy(fixture, &root.join(directory));
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-qm", "fixture"]);
    let tree = git(&root, &["rev-parse", "HEAD^{tree}"]);
    for entry in fs::read_dir(&root).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name() != ".git" {
            let path = entry.path();
            if entry.file_type().unwrap().is_dir() {
                fs::remove_dir_all(path).unwrap();
            } else {
                fs::remove_file(path).unwrap();
            }
        }
    }
    (root, tree)
}

/// What the runner gives the built-in for the commit `tree` of the repository at `root`, read from Git objects.
fn objects(root: &Path, tree: &str, inputs: Value) -> Context {
    let request = json!({
        "protocolVersion": 0,
        "projection": {"id": "database", "definition": {"id": "database", "extractor": ID, "inputs": inputs}},
        "repository": {
            "mode": "git-objects",
            "git": {"directory": root.join(".git"), "tree": tree},
            "revision": {"kind": "commit", "ref": "0".repeat(40), "commit": "0".repeat(40), "dirty": false},
        },
        "capabilities": {"trusted": false, "network": false},
    });
    Context::new(ID, request).unwrap()
}

fn golden(name: &str) -> Value {
    let text = fs::read_to_string(fixtures().join("goldens").join(format!("{name}.json"))).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn a_commit_read_from_git_objects_extracts_as_its_files_on_disk_do() {
    let (root, tree) = committed("bookshop", &fixtures().join("bookshop"), ".");
    let cx = objects(&root, &tree, json!({}));
    assert!(cx.directory().is_none());
    assert_eq!(testing::extract(&cx, collect).unwrap(), golden("bookshop"));
    let cx = objects(&root, &tree, json!({"apps": ["bookshop/catalog"]}));
    assert_eq!(testing::extract(&cx, collect).unwrap(), golden("bookshop-catalog"));
    // Apps the commit doesn't have have no tables.
    let cx = objects(&root, &tree, json!({"apps": ["nothing/*"]}));
    let extraction = testing::extract(&cx, collect).unwrap();
    assert_eq!((&extraction["presence"], &extraction["entities"]), (&json!("absent"), &json!([])));
    fs::remove_dir_all(&root).unwrap();
}
