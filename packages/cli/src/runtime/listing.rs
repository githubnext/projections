//! The examined revision's own files, listed for the extractor before any
//! prepare step writes dependencies or generated files beside them: the file
//! `repository.files` names.

use std::path::Path;

use anyhow::Result;
use serde_json::{Value, json};

use super::{placement::Placement, revision::Revision};

impl Placement {
    /// Names, in the request's `repository`, the revision's own files
    /// (`files`) and the build outputs the extractor is given (`buildOutputs`).
    pub(super) fn describe_files(&self, repository: &mut Value) {
        if !self.build_outputs.is_empty() {
            repository["buildOutputs"] = self.build_outputs.iter().map(|file| file["path"].clone()).collect();
        }
        if let Some(files) = &self.files {
            repository["files"] = json!({"file": files.path()});
        }
    }
}

/// A read-only file listing `files`, repository-relative, as a JSON array in
/// byte order: what `repository.files` names.
pub(super) fn files_list(files: &[String]) -> Result<tempfile::NamedTempFile> {
    let mut sorted: Vec<&str> = files.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    sorted.dedup();
    let mut file = tempfile::Builder::new().prefix("projections-files-").suffix(".json").tempfile()?;
    let mut writer = std::io::BufWriter::new(file.as_file_mut());
    serde_json::to_writer(&mut writer, &sorted)?;
    std::io::Write::flush(&mut writer)?;
    drop(writer);
    file.as_file().sync_all()?;
    Ok(file)
}

/// `revision`'s files present under `root`, a checkout of it: files a sparse
/// or partial checkout left out (in the working tree, skip-worktree entries,
/// which Git doesn't report as deleted) aren't there to read.
pub(super) fn on_disk(root: &Path, revision: &Revision) -> Vec<String> {
    revision
        .files
        .iter()
        .filter(|file| std::fs::symlink_metadata(root.join(file)).is_ok_and(|stat| stat.is_file() || stat.file_type().is_symlink()))
        .cloned()
        .collect()
}
