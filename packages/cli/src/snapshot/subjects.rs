//! The commit subjects a picture of a comparison names its panes with.

use std::path::Path;

use anyhow::Result;
use serde_json::Value;

/// The query parameters naming a comparison's commit subjects (`subjects`), read from the repository off the runtime.
pub(super) async fn parameters(repo: &Path, document: &Value) -> Result<String> {
    let (repo, document) = (repo.to_path_buf(), document.clone());
    let found = tokio::task::spawn_blocking(move || subjects(&repo, &document)).await?;
    Ok(found.iter().map(|(name, subject)| super::query(name, subject)).collect())
}

/// The subjects of a comparison's two commits, as `before-subject` and `after-subject`, so its panes' headings name
/// each commit as a pair picker does (`2749e6e7 · "Add auth"`). A side the repository doesn't hold (a saved comparison
/// from elsewhere, a supplied extraction, the working tree) has none and keeps its commit alone.
fn subjects(repo: &Path, document: &Value) -> Vec<(&'static str, String)> {
    if document["format"] != "projections.comparison" {
        return Vec::new();
    }
    let runner = crate::runtime::Runner::new(repo.to_path_buf(), false);
    [("before-subject", "before"), ("after-subject", "after")]
        .into_iter()
        .filter_map(|(name, side)| {
            let revision = &document[side]["provenance"]["revision"];
            let commit = revision["commit"].as_str().filter(|_| revision["kind"] != "working-tree")?;
            let subject = runner.commit_subject(commit).ok().filter(|subject| !subject.is_empty())?;
            Some((name, subject))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::process::Command;

    fn git(root: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.com",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(root)
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn comparison(before: Value, after: Value) -> Value {
        json!({"format": "projections.comparison",
            "before": {"provenance": {"revision": before}}, "after": {"provenance": {"revision": after}}})
    }

    #[test]
    fn names_each_commit_the_repository_holds_by_its_subject() {
        let root = tempfile::tempdir().unwrap();
        git(root.path(), &["init", "-q"]);
        git(
            root.path(),
            &["commit", "-q", "--allow-empty", "-m", "Add auth", "-m", "The body is left out."],
        );
        let head = git(root.path(), &["rev-parse", "HEAD"]);
        let unknown = "0".repeat(40);
        let document = comparison(
            json!({"kind": "commit", "ref": "HEAD", "commit": head}),
            json!({"kind": "working-tree", "commit": head}),
        );
        assert_eq!(subjects(root.path(), &document), [("before-subject", "Add auth".to_owned())]);
        let foreign = comparison(
            json!({"kind": "commit", "commit": unknown}),
            json!({"kind": "commit", "commit": head}),
        );
        assert_eq!(subjects(root.path(), &foreign), [("after-subject", "Add auth".to_owned())]);
        assert!(subjects(root.path(), &json!({"format": "projections.extraction"})).is_empty());
    }
}
