//! A `composer.lock`: every package Composer resolved for a project, read from its `packages` (what `require` needs)
//! and `packages-dev` (what only `require-dev` needs).

use crate::manifest::{Requirement, requirements};
use anyhow::Result;
use projections_extractor_sdk::redaction::url_without_credentials;
use projections_extractor_sdk::{Diagnostic, KeyLines, fail, json_pointer, parse_json, without_bom};
use serde_json::{Value, json};

/// The lockfile Composer writes beside a `composer.json`.
pub const LOCKFILE: &str = "composer.lock";

/// What a lockfile Composer can't have written fails with.
const UNREADABLE: &str = "The lockfile isn't one Composer writes: fix it, or run composer update to rewrite it";

/// The lockfile's lists of packages, and whether each holds development-only ones.
const SECTIONS: [(&str, bool); 2] = [("packages", false), ("packages-dev", true)];

/// A `dist` type that installs a package from a local directory: a path repository's.
const PATH_DIST: &str = "path";

/// One locked package.
pub struct Locked {
    /// Lowercased, as Composer compares package names.
    pub name: String,
    /// Its locked version (`3.8.1`, `dev-main`).
    pub version: String,
    /// Its `require`, `replace` and `provide`, each in name order.
    pub require: Vec<Requirement>,
    pub replace: Vec<Requirement>,
    pub provide: Vec<Requirement>,
    /// Locked from `packages-dev`: only development requirements need it.
    pub dev: bool,
    /// Where it comes from: its `source` URL, else its `dist` URL.
    pub source: Option<String>,
    /// The commit (or other reference) its source or dist pins, which moves without the version for a branch.
    pub reference: Option<String>,
    /// A path repository's directory, relative to the lockfile's (its `dist.url` when `dist.type` is `path`).
    pub path: Option<String>,
    /// The line of its `name`, for evidence.
    pub line: Option<usize>,
}

/// A `composer.lock`.
pub struct Lockfile {
    /// The file, as the extractor's context names it.
    pub path: String,
    /// Every locked package, `packages` first, in the lockfile's order.
    pub packages: Vec<Locked>,
}

impl Lockfile {
    /// Reads `source`, the lockfile at `path`. One that isn't a JSON object, or has an entry without a name or a version,
    /// fails, at its line.
    pub fn parse(path: &str, source: &str) -> Result<Self> {
        let source = without_bom(source);
        let value =
            parse_json(source).map_err(|error| fail(UNREADABLE, Some(Diagnostic::new(format!("not JSON: {error:#}")).at(path, None))))?;
        if !value.is_object() {
            return Err(fail(UNREADABLE, Some(Diagnostic::new("not a JSON object").at(path, None))));
        }
        let lines = KeyLines::json(source);
        let mut packages = vec![];
        for (section, dev) in SECTIONS {
            for (index, package) in value[section].as_array().into_iter().flatten().enumerate() {
                let (Some(name), Some(version)) = (package["name"].as_str(), package["version"].as_str()) else {
                    let line = lines.nearest(&json_pointer(&[section, &index.to_string(), "name"]));
                    return Err(fail(
                        UNREADABLE,
                        Some(
                            Diagnostic::new(format!("an entry of {section} has no name or version")).at(path, line.map(|line| line as u64)),
                        ),
                    ));
                };
                let path = (package["dist"]["type"] == PATH_DIST)
                    .then(|| package["dist"]["url"].as_str().map(str::to_owned))
                    .flatten();
                packages.push(Locked {
                    name: name.to_lowercase(),
                    version: version.to_owned(),
                    require: requirements(package.get("require")),
                    replace: requirements(package.get("replace")),
                    provide: requirements(package.get("provide")),
                    dev,
                    source: ["source", "dist"]
                        .iter()
                        .find_map(|field| package[field]["url"].as_str().filter(|_| path.is_none()))
                        .map(|url| url_without_credentials(url).into_owned()),
                    reference: ["source", "dist"]
                        .iter()
                        .find_map(|field| package[field]["reference"].as_str().filter(|reference| !reference.is_empty()))
                        .map(str::to_owned),
                    path,
                    line: lines.line(&json_pointer(&[section, &index.to_string(), "name"])),
                });
            }
        }
        Ok(Self {
            path: path.to_owned(),
            packages,
        })
    }

    /// The lockfile as evidence, at `line` when known.
    pub fn evidence(&self, line: Option<usize>) -> Value {
        let mut evidence = json!({"kind": "lockfile", "source": self.path});
        if let Some(line) = line {
            evidence["location"] = json!({"line": line});
        }
        evidence
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_both_sections_with_sources_references_and_path_packages() {
        let lockfile = Lockfile::parse(
            "composer.lock",
            r#"{
  "packages": [
    {
      "name": "Monolog/Monolog",
      "version": "3.8.1",
      "source": {"type": "git", "url": "https://github.com/Seldaek/monolog.git", "reference": "aef6ee73"},
      "dist": {"type": "zip", "url": "https://api.github.com/repos/Seldaek/monolog/zipball/aef6ee73", "reference": "aef6ee73"},
      "require": {"php": ">=8.1", "psr/log": "^2.0 || ^3.0"},
      "provide": {"psr/log-implementation": "3.0.0"}
    },
    {"name": "acme/billing", "version": "dev-main", "dist": {"type": "path", "url": "packages/billing", "reference": "0a1b"}}
  ],
  "packages-dev": [{"name": "phpunit/phpunit", "version": "11.5.2", "dist": {"type": "zip", "url": "https://example.com/phpunit.zip"}}]
}"#,
        )
        .unwrap();
        let [monolog, billing, phpunit] = &lockfile.packages[..] else {
            panic!("three packages");
        };
        assert_eq!(monolog.name, "monolog/monolog");
        assert_eq!(monolog.source.as_deref(), Some("https://github.com/Seldaek/monolog.git"));
        assert_eq!(monolog.reference.as_deref(), Some("aef6ee73"));
        assert_eq!(monolog.provide[0].name, "psr/log-implementation");
        assert_eq!(monolog.line, Some(4));
        assert_eq!(
            (billing.path.as_deref(), billing.source.as_deref()),
            (Some("packages/billing"), None)
        );
        assert!(!monolog.dev && phpunit.dev);
        assert_eq!(phpunit.reference, None);
    }

    #[test]
    fn a_source_loses_its_credentials() {
        let lockfile = Lockfile::parse(
            "composer.lock",
            r#"{"packages": [
  {"name": "acme/a", "version": "1.0.0", "source": {"type": "git", "url": "https://token:canary-composer@git.example.test/a.git"}},
  {"name": "acme/b", "version": "1.0.0", "dist": {"type": "zip", "url": "https://canary-composer@repo.example.test/b.zip"}}
]}"#,
        )
        .unwrap();
        let sources: Vec<_> = lockfile.packages.iter().map(|package| package.source.as_deref()).collect();
        assert_eq!(
            sources,
            [Some("https://git.example.test/a.git"), Some("https://repo.example.test/b.zip")]
        );
    }
}
