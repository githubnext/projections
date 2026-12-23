//! Whether an extraction failed for a package of the repository that isn't built: the compiler couldn't find a type
//! definition file or module (TS2688, TS2307) one of the revision's packages builds, or the failure names a file where
//! one's build puts its output. No install makes that, so the failure says it needs a build ([`note`]), as explore's
//! build need rule does ([`crate::explore::unbuilt_output`]), rather than blaming the packages the run borrowed.

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use crate::explore::Missing;

use super::constants::{MAX_MANIFEST_BYTES, MOST_MANIFESTS_READ, MOST_MISSING_READ};
use super::placement::Placement;

/// What the TypeScript compiler says it couldn't find, by name: a `compilerOptions.types` entry (TS2688) or a module
/// (TS2307).
static NAMED: LazyLock<Option<regex::Regex>> = LazyLock::new(|| {
    regex::Regex::new(
        r"Cannot find type definition file for '([^'\n]+)'|Cannot find module '([^'\n]+)' or its corresponding type declarations",
    )
    .ok()
});

/// A quoted string, which a tool's message about a file it couldn't find quotes it in (`Cannot find module '/…'`,
/// `File '/…' not found`).
static QUOTED: LazyLock<Option<regex::Regex>> = LazyLock::new(|| regex::Regex::new(r"'([^'\n]+)'").ok());

/// What explains a failed extraction's `error` that the extractor can't know, apart from a partial clone's fetches: that
/// it needs a build ([`note`]), whatever packages the run borrowed, else what it borrowed.
pub(super) fn or_borrowed(placement: &Placement, error: &anyhow::Error) -> Option<String> {
    note(placement, error).or_else(|| placement.borrowed.clone())
}

/// What a failed extraction's `error` means when it couldn't find a package's build output, in the revision `placement`
/// put on disk: that it needs a build. `None` otherwise, or when prepare steps that would have run didn't
/// ([`super::unprepared`] says so).
fn note(placement: &Placement, error: &anyhow::Error) -> Option<String> {
    let root = placement.root.as_deref().filter(|_| placement.unprepared.is_none())?;
    let said: Vec<String> = error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<super::ProcessFailure>())
        .filter(|failure| !failure.timed_out() && !failure.is_git())
        .flat_map(|failure| {
            let reported = super::reasons::structured(failure).map(|failed| failed.to_string());
            reported.into_iter().chain([failure.stderr()])
        })
        .collect();
    let prefixes = prefixes(root, placement.checkout.as_deref());
    let missing = missing(&said, &prefixes);
    if missing.is_empty() {
        return None;
    }
    let manifests = manifests(root, placement.files.as_ref()?.path());
    let manifests: Vec<&String> = manifests.iter().collect();
    let missing: Vec<Missing<'_>> = missing.iter().map(Named::missing).collect();
    crate::explore::unbuilt_output(root, &manifests, &missing).map(|unbuilt| unbuilt.note())
}

/// What a failure names as missing.
#[derive(Debug, PartialEq, Eq)]
enum Named {
    /// A module specifier or `compilerOptions.types` entry.
    Specifier(String),
    /// A file, relative to the revision.
    File(String),
}

impl Named {
    fn missing(&self) -> Missing<'_> {
        match self {
            Self::Specifier(specifier) => Missing::Specifier(specifier),
            Self::File(file) => Missing::File(file),
        }
    }
}

/// What `said` names as missing, at most [`MOST_MISSING_READ`]: a file made relative to the revision (by the first of
/// `prefixes` it is under), and none outside it.
fn missing(said: &[String], prefixes: &[PathBuf]) -> Vec<Named> {
    let (Some(named), Some(quoted)) = (NAMED.as_ref(), QUOTED.as_ref()) else {
        return Vec::new();
    };
    let specifiers = said
        .iter()
        .flat_map(|text| named.captures_iter(text))
        .filter_map(|found| found.get(1).or_else(|| found.get(2)))
        .map(|found| Named::Specifier(found.as_str().to_owned()));
    let files = said
        .iter()
        .flat_map(|text| quoted.captures_iter(text))
        .filter_map(|found| found.get(1))
        .filter_map(|found| relative(Path::new(found.as_str()), prefixes))
        .map(Named::File);
    specifiers.chain(files).take(MOST_MISSING_READ).collect()
}

/// The directories an absolute path a tool names may be under: the revision's, and where its installed packages are,
/// each as given and as the file system resolves it.
fn prefixes(root: &Path, checkout: Option<&Path>) -> Vec<PathBuf> {
    [Some(root), checkout]
        .into_iter()
        .flatten()
        .flat_map(|directory| [Some(directory.to_path_buf()), directory.canonicalize().ok()])
        .flatten()
        .collect()
}

/// `path`, absolute, relative to the first of `prefixes` it is under, `/`-separated.
fn relative(path: &Path, prefixes: &[PathBuf]) -> Option<String> {
    if !path.is_absolute() {
        return None;
    }
    let inside = prefixes.iter().find_map(|prefix| path.strip_prefix(prefix).ok())?;
    let parts: Vec<String> = inside
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect();
    Some(parts.join("/")).filter(|relative| !relative.is_empty())
}

/// The package manifests among the revision's files (the JSON array `listing` holds, repository-relative) that are
/// regular files under `root`, outside installed packages, at most [`MOST_MANIFESTS_READ`] of them: never a link, which
/// could lead outside the revision.
fn manifests(root: &Path, listing: &Path) -> Vec<String> {
    // A listing that can't be read names no packages: the failure keeps its own reason.
    let Some(files) = std::fs::read(listing)
        .ok()
        .and_then(|text| serde_json::from_slice::<Vec<String>>(&text).ok())
    else {
        return Vec::new();
    };
    files
        .into_iter()
        .filter(|file| file.rsplit('/').next() == Some("package.json") && !file.split('/').any(|part| part == "node_modules"))
        .filter(|file| {
            std::fs::symlink_metadata(root.join(file)).is_ok_and(|metadata| metadata.is_file() && metadata.len() <= MAX_MANIFEST_BYTES)
        })
        .take(MOST_MANIFESTS_READ)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_failure_names_missing_is_read_from_the_compiler_and_from_quoted_paths_in_the_revision() {
        let prefixes = [PathBuf::from("/revision"), PathBuf::from("/working")];
        let said = [
            "TS2688: Cannot find type definition file for '@acme/types/globals'.".to_owned(),
            "src/a.ts:1:1 - error TS2307: Cannot find module '@acme/core' or its corresponding type declarations.\nError: Cannot find module '/working/node_modules/@acme/core/dist/index.js' imported from '/elsewhere/x.js'".to_owned(),
        ];
        assert_eq!(
            missing(&said, &prefixes),
            [
                Named::Specifier("@acme/types/globals".to_owned()),
                Named::Specifier("@acme/core".to_owned()),
                Named::File("node_modules/@acme/core/dist/index.js".to_owned()),
            ]
        );
    }
}
