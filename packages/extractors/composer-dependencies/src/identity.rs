//! Stable entity IDs for projects and packages.

use crate::paths::shown;
use projections_extractor_sdk::{key, percent};
use std::collections::BTreeMap;

/// A project's ID: its directory (`project:.`, `project:packages%2Fbilling`), which, unlike its name, every manifest
/// has and no other shares.
pub(crate) fn project(directory: &str) -> String {
    key(&["project", shown(directory)])
}

/// How a lockfile locks a package: its version and the commit (or other reference) it pins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Pin {
    pub version: String,
    pub reference: Option<String>,
}

/// One package name's variants across the repository: how each lockfile locks it (by the directory of the project
/// whose lockfile it is), and whether a requirement leaves it unlocked.
#[derive(Default)]
struct Variants {
    locked: BTreeMap<String, Pin>,
    unlocked: bool,
}

impl Variants {
    /// Whether every lockfile that locks the name locks it alike, and no requirement leaves it unlocked: then the name
    /// alone is the package.
    fn agree(&self) -> bool {
        let mut pins = self.locked.values();
        let first = pins.next();
        !self.unlocked && pins.all(|pin| Some(pin) == first)
    }
}

/// Package IDs. Composer locks one version of a package per lockfile, so a package's name is its identity
/// (`package:symfony%2Fconsole`) and an upgrade, even a major one, is one modified package. When the repository's
/// lockfiles lock a name differently (another version, or the same branch at another commit), or a project without a
/// lockfile needs it unlocked besides, each lockfile's is told apart by the directory of the project whose lockfile it
/// is (`package:symfony%2Fconsole@apps%2Fadmin`), which an update in that lockfile doesn't move; the unlocked one keeps
/// the bare name.
#[derive(Default)]
pub(crate) struct Packages {
    variants: BTreeMap<String, Variants>,
}

impl Packages {
    /// Records that the lockfile of the project in `directory` locks `name` at `pin`.
    pub(crate) fn lock(&mut self, name: &str, directory: &str, pin: Pin) {
        let variants = self.variants.entry(name.to_owned()).or_default();
        variants.locked.insert(directory.to_owned(), pin);
    }

    /// Records that a requirement leaves `name` unlocked.
    pub(crate) fn unlock(&mut self, name: &str) {
        self.variants.entry(name.to_owned()).or_default().unlocked = true;
    }

    /// The ID of `name` as locked by the lockfile of the project in `directory`, or unlocked (`None`).
    pub(crate) fn id(&self, name: &str, directory: Option<&str>) -> String {
        let base = key(&["package", name]);
        let agreed = self.variants.get(name).is_none_or(Variants::agree);
        match directory {
            Some(directory) if !agreed => format!("{base}@{}", percent(shown(directory))),
            _ => base,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pin(version: &str, reference: &str) -> Pin {
        Pin {
            version: version.to_owned(),
            reference: Some(reference.to_owned()),
        }
    }

    #[test]
    fn a_name_is_the_identity_unless_lockfiles_disagree() {
        let mut packages = Packages::default();
        packages.lock("psr/log", "", pin("3.0.2", "f16e"));
        packages.lock("psr/log", "apps/admin", pin("3.0.2", "f16e"));
        assert_eq!(packages.id("psr/log", Some("apps/admin")), "package:psr%2Flog");
        // The same branch at two commits is two packages, each named by its lockfile's project.
        packages.lock("acme/sdk", "", pin("dev-main", "0a1b"));
        packages.lock("acme/sdk", "apps/admin", pin("dev-main", "9f8e"));
        assert_eq!(packages.id("acme/sdk", Some("")), "package:acme%2Fsdk@.");
        assert_eq!(packages.id("acme/sdk", Some("apps/admin")), "package:acme%2Fsdk@apps%2Fadmin");
        // Unlocked besides: the locked one is told apart, the unlocked one keeps the name.
        packages.lock("symfony/console", "", pin("v7.2.0", "e3f9"));
        packages.unlock("symfony/console");
        assert_eq!(packages.id("symfony/console", Some("")), "package:symfony%2Fconsole@.");
        assert_eq!(packages.id("symfony/console", None), "package:symfony%2Fconsole");
    }
}
