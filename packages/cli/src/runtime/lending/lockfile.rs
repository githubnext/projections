//! Whether an installed package may import one of the repository's workspace packages, told from the lockfile.

use std::path::Path;

use serde_json::Value;

/// The JavaScript lockfile nearest the working tree's `modules` (a `node_modules`, repository-relative): in its
/// directory or the closest above it that has one, chosen as [`crate::runtime::install::LOCKFILES`] orders them.
fn nearest_lockfile(root: &Path, modules: &str) -> Option<String> {
    let mut directory = Path::new(modules).parent();
    while let Some(at) = directory {
        let found = crate::runtime::install::LOCKFILES
            .iter()
            .map(|name| at.join(name))
            .find(|path| root.join(path).is_file());
        if let Some(path) = found {
            return Some(path.to_string_lossy().replace('\\', "/"));
        }
        directory = at.parent();
    }
    None
}

/// Whether an installed package in the working tree's `modules` (repository-relative) may import one of the workspace
/// packages `names`: Node resolves that import from where the installed package really is, the working tree, so it
/// loads the working tree's source. Told from an npm lockfile, which says each installed package's dependencies; with
/// any other lockfile, or none, it may.
pub(super) fn depended_on(root: &Path, modules: &str, names: &[String]) -> bool {
    let Some(lockfile) = nearest_lockfile(root, modules) else {
        return true;
    };
    if !["npm-shrinkwrap.json", "package-lock.json"]
        .iter()
        .any(|name| lockfile.ends_with(name))
    {
        return true;
    }
    let locked = std::fs::read(root.join(&lockfile)).ok();
    let Some(locked) = locked.and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok()) else {
        return true;
    };
    let Some(packages) = locked["packages"].as_object() else {
        return true;
    };
    packages
        .iter()
        .filter(|(key, entry)| key.contains("node_modules/") && entry["link"] != true)
        .any(|(_, entry)| {
            ["dependencies", "optionalDependencies", "peerDependencies"]
                .iter()
                .any(|field| names.iter().any(|name| entry[*field].get(name.as_str()).is_some()))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn npm_shrinkwrap_comes_before_package_lock() {
        let root = tempfile::tempdir().unwrap();
        for name in ["package-lock.json", "npm-shrinkwrap.json"] {
            std::fs::write(root.path().join(name), "{}").unwrap();
        }
        assert_eq!(
            nearest_lockfile(root.path(), "node_modules").as_deref(),
            Some("npm-shrinkwrap.json")
        );
    }
}
