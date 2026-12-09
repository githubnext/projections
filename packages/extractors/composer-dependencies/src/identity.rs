//! Stable entity IDs for projects and packages.

use crate::paths::shown;
use projections_extractor_sdk::{key, percent};
use std::collections::{BTreeMap, BTreeSet};

/// A project's ID: its directory (`project:.`, `project:packages%2Fbilling`), which, unlike its name, every manifest
/// has and no other shares.
pub(crate) fn project(directory: &str) -> String {
    key(&["project", shown(directory)])
}

/// A version's compatible line, the part a caret constraint keeps: its major version, or `0.<minor>` before 1.0
/// (`v6.4.1` is `6`, `0.4.2` is `0.4`). A branch version (`dev-main`) is its own line.
pub(crate) fn compatible_line(version: &str) -> String {
    let version = version.strip_prefix(['v', 'V']).unwrap_or(version);
    if version.starts_with("dev-") {
        return version.to_owned();
    }
    let core = version.split(['-', '+']).next().unwrap_or(version);
    let parts: Vec<&str> = core.split('.').collect();
    match parts.as_slice() {
        ["0", minor, ..] => format!("0.{minor}"),
        [major, ..] if !major.is_empty() => (*major).to_owned(),
        _ => version.to_owned(),
    }
}

/// Package IDs. Composer locks one version of a package per lockfile, so a package's name is its identity
/// (`package:symfony%2Fconsole`) and an upgrade, even a major one, is one modified package. Only when the
/// repository's lockfiles lock several versions of one name, or a project without a lockfile needs it unlocked
/// besides, are they told apart: a locked one by its compatible line (`@7`), or by its whole version when two share
/// the line; an unlocked one keeps the bare name.
#[derive(Default)]
pub(crate) struct Packages {
    /// Each name's versions, `None` for unlocked.
    variants: BTreeMap<String, BTreeSet<Option<String>>>,
}

impl Packages {
    pub(crate) fn add(&mut self, name: &str, version: Option<&str>) {
        self.variants.entry(name.to_owned()).or_default().insert(version.map(str::to_owned));
    }

    pub(crate) fn id(&self, name: &str, version: Option<&str>) -> String {
        let base = key(&["package", name]);
        let variants = self.variants.get(name);
        let (Some(version), Some(variants)) = (version, variants) else {
            return base;
        };
        if variants.len() < 2 {
            return base;
        }
        let line = compatible_line(version);
        let sharing = variants.iter().flatten().filter(|other| compatible_line(other) == line).count();
        let suffix = if sharing > 1 { version.to_owned() } else { line };
        format!("{base}@{}", percent(&suffix))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compatible_lines_keep_what_a_caret_keeps() {
        assert_eq!(compatible_line("v6.4.1"), "6");
        assert_eq!(compatible_line("11.5.2"), "11");
        assert_eq!(compatible_line("0.4.2"), "0.4");
        assert_eq!(compatible_line("2.x-dev"), "2");
        assert_eq!(compatible_line("dev-main"), "dev-main");
    }

    #[test]
    fn a_name_is_the_identity_unless_versions_must_be_told_apart() {
        let mut packages = Packages::default();
        packages.add("psr/log", Some("3.0.2"));
        assert_eq!(packages.id("psr/log", Some("3.0.2")), "package:psr%2Flog");
        packages.add("symfony/console", Some("v6.4.1"));
        packages.add("symfony/console", Some("v7.2.0"));
        packages.add("symfony/console", None);
        assert_eq!(packages.id("symfony/console", Some("v6.4.1")), "package:symfony%2Fconsole@6");
        assert_eq!(packages.id("symfony/console", None), "package:symfony%2Fconsole");
        packages.add("monolog/monolog", Some("3.7.0"));
        packages.add("monolog/monolog", Some("3.8.1"));
        assert_eq!(packages.id("monolog/monolog", Some("3.8.1")), "package:monolog%2Fmonolog@3.8.1");
    }
}
