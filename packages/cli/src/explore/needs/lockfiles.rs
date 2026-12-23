//! The lockfile need detector: a lockfile the proposal's extractor would read whose version it doesn't read (a newer
//! `bun.lock` than `workspace-dependencies` reads, say), so extracting fails until a Projections that reads it is
//! installed; or lockfiles for several package managers (`package-lock.json` and `bun.lock`) and no `packageManager`
//! to choose between them, so every extraction fails until one is set. `projections doctor` says the same of a
//! definition.

use serde_json::Value;
use std::path::Path;

/// The lockfile detector: an `install` need, for a newer Projections, when the candidate's lockfile can't be read, and a
/// blocking `configuration` need when the package manager whose rules apply can't be told, in the extractor's words.
pub(super) fn detect(root: &Path, files: &[String], candidate: &Value) -> Vec<super::Need> {
    use super::{Kind, Need};
    use crate::doctor::lockfiles::{undetected, unsupported};

    let definition = &candidate["definition"];
    let unchosen = undetected(root, files, definition).map(|message| Need::blocking(Kind::Configuration, message));
    let unread = unsupported(root, files, definition).map(|message| Need::new(Kind::Install, message));
    unchosen.into_iter().chain(unread).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn a_lockfile_newer_than_its_extractor_reads_is_a_need() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("package.json"), r#"{"name":"app"}"#).unwrap();
        std::fs::write(
            root.path().join("bun.lock"),
            r#"{"lockfileVersion": 4, "workspaces": {}, "packages": {}}"#,
        )
        .unwrap();
        let candidate = json!({"definition": {"id": "workspace-dependencies", "extractor": "workspace-dependencies"}});
        let files = ["bun.lock".to_owned(), "package.json".to_owned()];
        let found = super::detect(root.path(), &files, &candidate);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].message.starts_with("Cannot read bun.lock: lockfileVersion 4 is newer"),
            "{found:?}"
        );
        // A lockfile extraction doesn't list (Git ignores it) isn't read; nor is another extractor's.
        assert!(super::detect(root.path(), &files[1..], &candidate).is_empty());
        assert!(super::detect(root.path(), &files, &json!({"definition": {"extractor": "cargo-dependencies"}})).is_empty());
        // Nor is a symlink, which extraction refuses: it may name what never ends (`/dev/zero`).
        #[cfg(unix)]
        {
            std::fs::rename(root.path().join("bun.lock"), root.path().join("old.lock")).unwrap();
            std::os::unix::fs::symlink(root.path().join("old.lock"), root.path().join("bun.lock")).unwrap();
            assert!(super::detect(root.path(), &files, &candidate).is_empty());
        }
        // The version it reads needs nothing.
        std::fs::remove_file(root.path().join("bun.lock")).unwrap();
        std::fs::write(
            root.path().join("bun.lock"),
            r#"{"lockfileVersion": 3, "workspaces": {}, "packages": {}}"#,
        )
        .unwrap();
        assert!(super::detect(root.path(), &files, &candidate).is_empty());
    }

    #[test]
    fn lockfiles_for_several_package_managers_and_no_package_manager_block() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("package.json"), r#"{"name":"app"}"#).unwrap();
        std::fs::write(root.path().join("package-lock.json"), r#"{"lockfileVersion": 3, "packages": {}}"#).unwrap();
        std::fs::write(
            root.path().join("bun.lock"),
            r#"{"lockfileVersion": 1, "workspaces": {}, "packages": {}}"#,
        )
        .unwrap();
        let candidate = json!({"definition": {"id": "workspace-dependencies", "extractor": "workspace-dependencies"}});
        let files = ["bun.lock".to_owned(), "package-lock.json".to_owned(), "package.json".to_owned()];
        let found = super::detect(root.path(), &files, &candidate);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].kind, found[0].blocking), (super::super::Kind::Configuration, true));
        assert_eq!(
            found[0].message,
            "Lockfiles for several package managers are present: set packageManager in package.json, or inputs.packageManager. First: The lockfiles present are package-lock.json, bun.lock"
        );
        // packageManager in package.json, or the input, chooses one; so does a lockfile extraction doesn't list.
        let chosen = json!({"definition": {"extractor": "workspace-dependencies", "inputs": {"packageManager": "bun"}}});
        assert!(super::detect(root.path(), &files, &chosen).is_empty());
        assert!(super::detect(root.path(), &files[1..], &candidate).is_empty());
        std::fs::write(root.path().join("package.json"), r#"{"name":"app","packageManager":"bun@1.2.0"}"#).unwrap();
        assert!(super::detect(root.path(), &files, &candidate).is_empty());
    }
}
