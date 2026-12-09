//! Which `composer.json` files are projects, and where a path repository's directories are.

/// The file Composer reads a package's manifest from.
pub(crate) const MANIFEST: &str = "composer.json";

/// Directories whose manifests aren't the repository's projects: installed dependencies (Composer's default
/// `vendor-dir`, and npm's) and test fixtures, which hold manifests of packages a test builds (Symfony's
/// `Tests/Fixtures`, say).
const IGNORED: [&str; 6] = ["vendor", "node_modules", "fixtures", "Fixtures", "__fixtures__", "testdata"];

/// Whether `path` (relative to the extractor's root) is inside a directory whose manifests aren't projects
/// ([`IGNORED`]).
pub(crate) fn ignored(path: &str) -> bool {
    let mut segments: Vec<&str> = path.split('/').collect();
    segments.pop();
    segments.iter().any(|segment| IGNORED.contains(segment))
}

/// `relative` (a path repository's `url`) resolved against `directory` (a project's, empty for the root), with `.` and
/// `..` segments applied: `None` when it is absolute, names a home directory or a URL, or leaves the root. The root
/// itself is the empty path.
pub(crate) fn join(directory: &str, relative: &str) -> Option<String> {
    if relative.starts_with('/') || relative.starts_with('~') || relative.contains(':') || relative.contains('\\') {
        return None;
    }
    let mut parts: Vec<&str> = directory.split('/').filter(|part| !part.is_empty()).collect();
    for part in relative.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// The characters that make a path repository's `url` a glob of directories (`packages/*`) rather than one.
const GLOB_CHARACTERS: [char; 4] = ['*', '?', '[', '{'];

/// Whether a path repository's resolved `url` is a glob.
pub(crate) fn is_glob(url: &str) -> bool {
    url.contains(GLOB_CHARACTERS)
}

/// A project directory as its data and ID name it: `.` for the root.
pub(crate) fn shown(directory: &str) -> &str {
    if directory.is_empty() { "." } else { directory }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dependencies_and_fixtures_hold_no_projects() {
        assert!(ignored("vendor/laravel/framework/composer.json"));
        assert!(ignored("src/Symfony/Component/Console/Tests/Fixtures/app/composer.json"));
        assert!(ignored("tools/node_modules/x/composer.json"));
        assert!(!ignored("composer.json"));
        assert!(!ignored("src/Illuminate/Support/composer.json"));
        assert!(!ignored("vendor.json"));
    }

    #[test]
    fn path_repositories_resolve_inside_the_repository_only() {
        assert_eq!(join("", "packages/*").as_deref(), Some("packages/*"));
        assert_eq!(join("apps/shop", "../../packages/billing").as_deref(), Some("packages/billing"));
        assert_eq!(join("apps/shop", "./").as_deref(), Some("apps/shop"));
        assert_eq!(join("apps", "../..").as_deref(), None);
        assert_eq!(join("", "/opt/packages/x"), None);
        assert_eq!(join("", "~/code/x"), None);
        assert!(is_glob("packages/*") && !is_glob("packages/billing"));
    }
}
