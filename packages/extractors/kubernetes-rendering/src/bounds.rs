//! Where building a chart's dependencies may read and write: only inside the repository.

use crate::dependencies::{self, Dependency};
use projections_extractor_sdk::Context;
use std::path::Path;

/// Whether `path` is a real directory, never a link, or isn't there.
pub(crate) fn real_or_absent(path: &Path) -> bool {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) => metadata.is_dir(),
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    }
}

/// Whether the local dependency `dependency` of the chart at `relative` (`file://../common`) is in the repository: a
/// relative path that stays within it, and, where it exists, really is there through any links on the way. An absolute
/// one (`file:///srv/common`, `file://C:/common`) never is.
pub(crate) fn in_repository(cx: &Context, relative: &str, dependency: &Dependency) -> bool {
    let path = dependency.repository.trim_start_matches(dependencies::LOCAL_SCHEME);
    let drive = path.as_bytes().get(1) == Some(&b':');
    if path.starts_with(['/', '\\']) || drive {
        return false;
    }
    let (root, project) = match cx.repository_root() {
        Some(root) => (root, cx.project()),
        None => (cx.root(), ""),
    };
    let Some(local) = crate::build::joined(&crate::build::within_chart(project, relative), path) else {
        return false;
    };
    match (root.join(&local).canonicalize(), root.canonicalize()) {
        (Ok(place), Ok(root)) => place.starts_with(root),
        // One that isn't there is no read outside it: Helm says it is missing.
        _ => true,
    }
}
