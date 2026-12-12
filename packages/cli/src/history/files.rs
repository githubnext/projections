//! What changed between two trees, for a host judging whether a result is out
//! of date: the working tree's tree, the files that differ, and a scope's
//! identity in a tree. Hosts ask the CLI rather than running Git themselves.

use anyhow::{Result, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{STATUS_LIMIT, WORKING_TREE};
use crate::runtime::Runner;

/// The most scope paths a scope identity is taken over.
const SCOPE_LIMIT: usize = 1024;

fn object_id(value: &str) -> bool {
    [40, 64].contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// A side's Git tree: the working tree's (the tree `git add -A` would commit), or a commit's or tree's.
fn tree(runner: &Runner, root: &std::path::Path, side: &str) -> Result<String> {
    if side == WORKING_TREE {
        return runner.working_tree();
    }
    ensure!(!side.is_empty() && !side.starts_with('-'), "Invalid Git revision");
    Ok(runner
        .git_text(root, &["rev-parse", "--verify", "--end-of-options", &format!("{side}^{{tree}}")])?
        .trim()
        .to_owned())
}

/// `GET /api/files`: the trees of `from` and `to` (revisions, trees or `working-tree`, its untracked files included)
/// and the repository-relative files that differ between them, with the project's prefix in the repository.
pub fn files(runner: &Runner, from: &str, to: &str) -> Result<Value> {
    let root = runner.repository_root()?;
    let (from, to) = if from == to {
        let tree = tree(runner, &root, from)?;
        (tree.clone(), tree)
    } else {
        (tree(runner, &root, from)?, tree(runner, &root, to)?)
    };
    let files: Vec<String> = if from == to {
        Vec::new()
    } else {
        let output = runner.git(
            &root,
            &["diff", "--no-renames", "--name-only", "-z", "--end-of-options", &from, &to, "--"],
            None,
            STATUS_LIMIT,
        )?;
        String::from_utf8_lossy(&output)
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(str::to_owned)
            .collect()
    };
    Ok(json!({"from": from, "to": to, "files": files, "prefix": crate::project::prefix()}))
}

/// `sha256:<hex>` of `path=object\0` for each scope path, in order, a path the tree lacks being `absent`: a scope's
/// identity in a tree, as local execution records `scopedTree` for a scope without globs.
pub fn scope_digest<'a>(entries: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    let mut hasher = Sha256::new();
    for (path, object) in entries {
        hasher.update(path.as_bytes());
        hasher.update(b"=");
        hasher.update(object.as_bytes());
        hasher.update(b"\0");
    }
    format!("sha256:{:x}", hasher.finalize())
}

/// `GET /api/scoped-tree`: the identity of `scope` (repository-relative paths) in `tree`.
pub fn scoped_tree(runner: &Runner, tree: &str, scope: &[String]) -> Result<Value> {
    ensure!(object_id(tree), "tree is a Git tree's ID");
    ensure!(scope.len() <= SCOPE_LIMIT, "A scope has at most {SCOPE_LIMIT} paths");
    ensure!(
        scope.iter().all(|path| !path.contains(['\n', '\r', '\0'])),
        "A scope path is one line"
    );
    let root = runner.repository_root()?;
    let queries: String = scope.iter().map(|path| format!("{tree}:{path}\n")).collect();
    let found = runner.git(&root, &["cat-file", "--batch-check"], Some(queries.as_bytes()), STATUS_LIMIT)?;
    let found = String::from_utf8_lossy(&found);
    let objects: Vec<&str> = found
        .lines()
        .map(|line| match line.split_once(' ') {
            Some((object, kind)) if !kind.ends_with("missing") => object,
            _ => "absent",
        })
        .collect();
    ensure!(objects.len() == scope.len(), "Git didn't answer for every scope path");
    let digest = scope_digest(scope.iter().map(String::as_str).zip(objects));
    Ok(json!({"scopedTree": digest}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scope_digest_hashes_each_path_and_its_object_in_order() {
        // The same digest local execution records (and VS Code computed): sha256 of `a=x\0b=absent\0`.
        assert_eq!(
            scope_digest([("a", "x"), ("b", "absent")]),
            format!("sha256:{:x}", Sha256::digest(b"a=x\0b=absent\0"))
        );
        assert_ne!(scope_digest([("a", "x"), ("b", "y")]), scope_digest([("b", "y"), ("a", "x")]));
    }

    #[test]
    fn a_scopes_identity_is_each_paths_object_and_changes_only_with_them() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        let runner = Runner::new(root.into(), false);
        let git = |args: &[&str]| {
            String::from_utf8(runner.git(root, args, None, STATUS_LIMIT).unwrap())
                .unwrap()
                .trim()
                .to_owned()
        };
        let commit = |message: &str| {
            git(&["add", "--all"]);
            git(&[
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@e",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "--quiet",
                "-m",
                message,
            ]);
            git(&["rev-parse", "HEAD^{tree}"])
        };
        git(&["init", "--quiet", "--template="]);
        std::fs::create_dir_all(root.join("api")).unwrap();
        std::fs::write(root.join("api/index.ts"), "export const a = 1\n").unwrap();
        std::fs::write(root.join("README.md"), "readme\n").unwrap();
        let first = commit("one");
        let scope = ["api".to_owned(), "missing".to_owned()];
        let identity = |tree: &str| {
            scoped_tree(&runner, tree, &scope).unwrap()["scopedTree"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        let api = git(&["rev-parse", &format!("{first}:api")]);
        assert_eq!(identity(&first), scope_digest([("api", api.as_str()), ("missing", "absent")]));
        // Outside the scope: the same identity. Inside: another.
        std::fs::write(root.join("README.md"), "changed\n").unwrap();
        assert_eq!(identity(&commit("two")), identity(&first));
        std::fs::write(root.join("api/index.ts"), "export const a = 2\n").unwrap();
        assert_ne!(identity(&commit("three")), identity(&first));
        // What changed between two trees, and the working tree's, untracked files included.
        std::fs::write(root.join("new.txt"), "new\n").unwrap();
        let changed = files(&runner, &first, "working-tree").unwrap();
        assert_eq!(changed["files"], serde_json::json!(["README.md", "api/index.ts", "new.txt"]));
        assert!(scoped_tree(&runner, "HEAD", &scope).is_err(), "a tree's ID, never a ref");
    }
}
