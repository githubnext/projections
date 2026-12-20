//! The scope a request declares (`repository.declaredScope`), with its globs as written: the runner's own matcher
//! (packages/cli/src/runtime/scope.rs), so a subject anchor is checked against it as the runner reads it.

use globset::GlobBuilder;

/// The characters that make a scope's path a glob rather than a file or directory, as the runner reads them.
const GLOB_CHARACTERS: &[char] = &['*', '?', '[', '{'];

/// Whether `path` (repository-relative) is within `scope` as the runner reads a declared one: it is, or is inside, one
/// of its files or directories, or it or a directory holding it matches one of its globs.
pub(crate) fn within_declared(scope: &[String], path: &str) -> bool {
    scope.iter().any(|entry| {
        if entry.is_empty() || path == entry || path.strip_prefix(entry.as_str()).is_some_and(|rest| rest.starts_with('/')) {
            return true;
        }
        let Some(matcher) = entry
            .contains(GLOB_CHARACTERS)
            .then(|| GlobBuilder::new(entry).literal_separator(true).build().ok())
            .flatten()
            .map(|glob| glob.compile_matcher())
        else {
            return false;
        };
        matcher.is_match(path) || path.match_indices('/').any(|(at, _)| matcher.is_match(&path[..at]))
    })
}
