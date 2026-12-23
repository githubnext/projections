//! The scope a request declares (`repository.declaredScope`), with its globs as written: the runner's own matcher
//! (packages/cli/src/runtime/scope.rs), so a subject anchor is checked against it as the runner reads it.

use globset::{GlobBuilder, GlobMatcher};

/// The characters that make a scope's path a glob rather than a file or directory, as the runner reads them.
const GLOB_CHARACTERS: &[char] = &['*', '?', '[', '{'];

/// The endings of a glob that hold every path inside the directory the rest of it names, so a subject anchor may name
/// that directory: `notes/**`, `packages/*` and `src/**/*` each hold anything inside theirs.
const COVERING_ENDINGS: &[&str] = &["/**/*", "/**", "/*"];

/// A scope's path as a glob, or `None` when it isn't one or the runner's matcher doesn't compile it.
fn matcher(entry: &str) -> Option<GlobMatcher> {
    entry
        .contains(GLOB_CHARACTERS)
        .then(|| GlobBuilder::new(entry).literal_separator(true).build().ok())
        .flatten()
        .map(|glob| glob.compile_matcher())
}

/// Whether the glob `entry` holds everything inside the directory `path`: it ends in one of [`COVERING_ENDINGS`] and
/// the rest of it names `path`, as the path it is or as a glob (`notes/**` covers `notes`, but not `notesx`).
fn covers(entry: &str, path: &str) -> bool {
    COVERING_ENDINGS
        .iter()
        .filter_map(|ending| entry.strip_suffix(ending))
        .any(|rest| path == rest || matcher(rest).is_some_and(|rest| rest.is_match(path)))
}

/// Whether `path` (repository-relative) is within `scope` as the runner reads a declared one: it is, or is inside, one
/// of its files or directories, or it or a directory holding it matches one of its globs, or it is a directory one of
/// its globs covers, whose files the revision's listing then holds every one of.
pub(crate) fn within_declared(scope: &[String], path: &str) -> bool {
    scope.iter().any(|entry| {
        if entry.is_empty() || path == entry || path.strip_prefix(entry.as_str()).is_some_and(|rest| rest.starts_with('/')) {
            return true;
        }
        let Some(matcher) = matcher(entry) else {
            return false;
        };
        matcher.is_match(path)
            || covers(entry, path)
            || path.match_indices('/').any(|(at, _)| matcher.is_match(&path[..at]))
    })
}
