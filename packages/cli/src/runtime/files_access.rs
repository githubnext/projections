//! Where a custom extractor that only reads files (`extractor.access: files`) examines another commit: a temporary
//! copy, with nothing the environment prepares.

use std::path::PathBuf;

use super::{lending::Lent, placement::Placement, revision::Revision};

/// The placement of a run in the temporary copy at `root`, whose files `files` lists, held in `held` with what else
/// the run keeps, whose extractor runs in `cwd` (empty for the copy itself): no prepare step runs there, and nothing is
/// installed, so it has no checkout. The working tree's installed packages lent to it (`lent`) are only for the
/// extractor's imports.
pub(super) fn placement(
    examined: &Revision,
    root: PathBuf,
    files: tempfile::NamedTempFile,
    cwd: PathBuf,
    held: Vec<Revision>,
    lent: Vec<Lent>,
    notes: Vec<String>,
) -> Placement {
    Placement {
        mode: "materialized",
        cwd: if cwd.as_os_str().is_empty() { root.clone() } else { cwd },
        root: Some(root),
        checkout: None,
        git: None,
        source: "local-materialized",
        strategy: None,
        fidelity: "exact",
        tree: examined.tree.clone(),
        limitations: [
            examined.materialized_limitation().to_owned(),
            "Its extractor only reads the revision's files (access: files), so no prepare step ran and no dependencies were installed; its imports resolve the working tree's installed packages, as they do in place."
                .to_owned(),
        ]
        .into_iter()
        .chain(notes)
        .collect(),
        check: None,
        prepared: Vec::new(),
        build_outputs: Vec::new(),
        files: Some(files),
        install_failed: false,
        borrowed: None,
        unprepared: None,
        _lent: lent,
        _lease: None,
        _scratch: Vec::new(),
        _held: held,
        scope: None,
    }
}
