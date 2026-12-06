//! Which packages a workspace selector (`--filter`, `--workspace`, `--scope`) chooses.

use super::join;

/// Whether `selectors` choose the package `name` at `package` (repository-relative), for a command run in `from`: one
/// of them does (any does when all of them exclude), and none excludes it or might.
pub(super) fn selected(selectors: &[String], bare: bool, name: &str, package: &str, from: &str) -> bool {
    let (excluding, choosing): (Vec<&String>, Vec<&String>) = selectors.iter().partition(|selector| selector.starts_with('!'));
    if excluding
        .iter()
        .any(|selector| chooses(&selector[1..], bare, name, package, from) != Some(false))
    {
        return false;
    }
    choosing.is_empty()
        || choosing
            .iter()
            .any(|selector| chooses(selector, bare, name, package, from) == Some(true))
}

/// Whether a selector chooses the package, or `None` where that depends on what explore doesn't resolve: the packages'
/// dependencies (`pkg...`, `...pkg`, other than `pkg` itself) or Git (`[main]`). A name pattern's `*` matches any
/// characters, `/` too; a directory's matches within one path segment.
fn chooses(selector: &str, bare: bool, name: &str, package: &str, from: &str) -> Option<bool> {
    if selector.contains('[') {
        return None;
    }
    let base = selector.trim_start_matches("...").trim_end_matches("...");
    let graph = base.len() != selector.len();
    let (base, itself) = match base.strip_prefix('^').or_else(|| base.strip_suffix('^')) {
        Some(base) => (base, false),
        None => (base, true),
    };
    let directory_matches = |pattern: &str| super::super::super::glob(&join(from, pattern)).is_ok_and(|glob| glob.is_match(package));
    let name_matches = |subject: &str| {
        let pattern = base.split('*').map(regex::escape).collect::<Vec<_>>().join(".*");
        regex::Regex::new(&format!("^{pattern}$")).is_ok_and(|pattern| pattern.is_match(subject))
    };
    let hit = match base.strip_prefix('{').and_then(|base| base.strip_suffix('}')) {
        Some(directory) => directory_matches(directory),
        None if base.starts_with('.') => directory_matches(base),
        None => {
            name_matches(name)
                || (bare && name.rsplit_once('/').is_some_and(|(_, unscoped)| name_matches(unscoped)))
                || (base.contains('/') && !base.starts_with('@') && directory_matches(base))
        }
    };
    match (hit, graph) {
        (true, _) if itself => Some(true),
        (_, true) => None,
        _ => Some(false),
    }
}
