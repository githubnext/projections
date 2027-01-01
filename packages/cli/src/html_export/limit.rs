//! GitHub's limit for a pull request artifact page, which the artifact contract states for the CLI and the Action
//! alike, and the page the CLI writes under it: without its custom renderer only when that makes it fit.

use std::path::Path;

use anyhow::Result;

use super::{Exported, Request, export, oversize_notice, size};

/// Whether GitHub takes a page of `bytes` as a pull request artifact (an `embedded_html` artifact's body): at most the
/// artifact contract's `pullRequestArtifact.maxBytes`, 1 MiB, which the Action publishes by too.
pub fn fits_pr_artifact(bytes: usize) -> bool {
    bytes <= crate::ci_artifacts::max_pr_artifact_bytes()
}

/// Whether a pull request artifact page leaves out its custom renderer: only when the page is `with_custom` bytes with
/// it, more than GitHub takes, and `without` bytes without it, which GitHub takes. A page over the limit either way
/// keeps its renderer, since leaving it out wouldn't get the page published.
fn withholds_custom(with_custom: usize, without: usize) -> bool {
    !fits_pr_artifact(with_custom) && fits_pr_artifact(without)
}

/// The pull request artifact page to write, from `page`, which gives its request with its custom renderer, or withheld
/// for a reason: with the renderer when the page carries one and either fits with it or is over the limit without it
/// too, the second value then its size without it; otherwise without it, the page saying why. Each page is exported
/// once, and the renderer loaded only for the first.
pub fn pr_artifact_page(page: impl Fn(Option<String>) -> Request) -> Result<(Exported, Option<usize>)> {
    let exported = export(&page(None))?;
    let size = exported.html.len();
    let Some(custom) = exported.custom.as_ref().filter(|_| !fits_pr_artifact(size)) else {
        return Ok((exported, None));
    };
    let withheld = export(&page(Some(oversize_notice(custom, size))))?;
    let without = withheld.html.len();
    if withholds_custom(size, without) {
        Ok((withheld, None))
    } else {
        Ok((exported, Some(without)))
    }
}

/// What the CLI warns of the pull request artifact page of `bytes` it wrote to `path`, when GitHub won't take it;
/// `without_custom` is its size without the custom renderer it kept, over the limit too.
pub fn pr_artifact_warning(path: &Path, bytes: usize, without_custom: Option<usize>) -> Option<String> {
    if fits_pr_artifact(bytes) {
        return None;
    }
    let page = format!(
        "{} is {} ({bytes} bytes), over GitHub's {} limit for a pull request artifact",
        path.display(),
        size(bytes),
        pr_artifact_limit()
    );
    if let Some(without) = without_custom {
        Some(format!(
            "{page} even without its custom renderer ({without} bytes), so it keeps the renderer; GitHub won't take it"
        ))
    } else {
        Some(format!("{page}; GitHub won't take it"))
    }
}

/// GitHub's limit for a pull request artifact as pages and warnings say it: `1 MiB`.
pub fn pr_artifact_limit() -> String {
    mebibytes(crate::ci_artifacts::max_pr_artifact_bytes()).replace(".0", "")
}

/// `bytes` in mebibytes, as a pull request artifact's limit is stated: `3.0 MiB`.
pub(super) fn mebibytes(bytes: usize) -> String {
    format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pull_request_artifact_page_leaves_out_its_custom_renderer_only_when_that_makes_it_fit() {
        assert!(fits_pr_artifact(1_048_576), "GitHub takes 1,048,576 bytes");
        assert!(!fits_pr_artifact(1_048_577), "and refuses one more");
        assert_eq!(pr_artifact_limit(), "1 MiB");
        assert!(!withholds_custom(1_048_576, 2_000), "a page that fits keeps its renderer");
        assert!(
            withholds_custom(1_048_577, 1_048_576),
            "one that fits only without it leaves it out"
        );
        assert!(
            !withholds_custom(3_193_535, 2_633_894),
            "one over the limit either way keeps it, since leaving it out wouldn't get it published"
        );
        let page = Path::new("pr-artifacts/map.html");
        assert_eq!(pr_artifact_warning(page, 1_048_576, None), None);
        assert_eq!(
            pr_artifact_warning(page, 2_633_894, None).unwrap(),
            "pr-artifacts/map.html is 2.6 MB (2633894 bytes), over GitHub's 1 MiB limit for a pull request artifact; GitHub won't take it"
        );
        assert_eq!(
            pr_artifact_warning(page, 3_193_535, Some(2_633_894)).unwrap(),
            "pr-artifacts/map.html is 3.2 MB (3193535 bytes), over GitHub's 1 MiB limit for a pull request artifact even without its custom renderer (2633894 bytes), so it keeps the renderer; GitHub won't take it"
        );
    }
}
