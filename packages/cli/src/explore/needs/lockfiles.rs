//! The lockfile need detector: a lockfile the proposal's extractor would read whose version it doesn't read (a newer
//! `bun.lock` than `workspace-dependencies` reads, say), so extracting fails until a Projections that reads it is
//! installed. `projections doctor` says the same of a definition.

use serde_json::Value;
use std::path::Path;

/// The lockfile detector: an `install` need, for a newer Projections, when the candidate's lockfile can't be read.
pub(super) fn detect(root: &Path, candidate: &Value) -> Vec<super::Need> {
    of(&crate::project::directory(root), &candidate["definition"])
        .map(|message| super::Need::new(super::Kind::Install, message))
        .into_iter()
        .collect()
}

/// Why the lockfile `definition`, of the project at `project`, reads can't be read because of its version.
fn of(project: &Path, definition: &Value) -> Option<String> {
    crate::doctor::unsupported_lockfile(project, definition)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn a_lockfile_newer_than_its_extractor_reads_is_a_need() {
        let project = tempfile::tempdir().unwrap();
        std::fs::write(project.path().join("package.json"), r#"{"name":"app"}"#).unwrap();
        std::fs::write(
            project.path().join("bun.lock"),
            r#"{"lockfileVersion": 4, "workspaces": {}, "packages": {}}"#,
        )
        .unwrap();
        let definition = json!({"id": "workspace-dependencies", "extractor": "workspace-dependencies"});
        let found = super::of(project.path(), &definition).unwrap();
        assert!(found.starts_with("Cannot read bun.lock: lockfileVersion 4 is newer"), "{found}");
        // The version it reads, or another extractor, needs nothing.
        std::fs::write(
            project.path().join("bun.lock"),
            r#"{"lockfileVersion": 3, "workspaces": {}, "packages": {}}"#,
        )
        .unwrap();
        assert_eq!(super::of(project.path(), &definition), None);
        assert_eq!(super::of(project.path(), &json!({"extractor": "cargo-dependencies"})), None);
    }
}
