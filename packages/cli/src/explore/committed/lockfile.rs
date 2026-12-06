//! The version of a package a committed lockfile resolves for an importer: pnpm's `pnpm-lock.yaml` and npm's
//! `package-lock.json` (or `npm-shrinkwrap.json`). A directory whose nearest lockfile is another package manager's
//! (Yarn's, Bun's) resolves nothing here.

use serde_json::Value;

use super::range::Version;
use super::{Committed, join};

/// The lockfiles that may govern a directory, the nearest first: those read here, and those that stop the search.
const LOCKFILES: [&str; 6] = [
    "pnpm-lock.yaml",
    "npm-shrinkwrap.json",
    "package-lock.json",
    "yarn.lock",
    "bun.lock",
    "bun.lockb",
];

/// The version of `package` the lockfile nearest above `directory` (project-relative, the declaring manifest's)
/// resolves for it, with the package installed in its place when it is an alias.
pub(super) fn resolved(committed: &Committed, directory: &str, package: &str) -> Option<(Option<String>, Version)> {
    let (root, name) = committed.nearest(directory, &LOCKFILES)?;
    let text = committed.text(&join(&root, &name))?;
    let importer = match directory.strip_prefix(root.as_str()).map(|rest| rest.trim_start_matches('/')) {
        Some("") | None => ".".to_owned(),
        Some(rest) => rest.to_owned(),
    };
    match name.as_str() {
        "pnpm-lock.yaml" => pnpm(&text, &importer, package),
        "npm-shrinkwrap.json" | "package-lock.json" => npm(&text, &importer, package),
        _ => None,
    }
}

/// From a `package-lock.json` of version 2 or 3, as Node resolves `package` from the importer: its own
/// `node_modules`, then each directory's above it.
fn npm(text: &str, importer: &str, package: &str) -> Option<(Option<String>, Version)> {
    let lock: Value = serde_json::from_str(projections_extractor_sdk::without_bom(text)).ok()?;
    let packages = lock["packages"].as_object()?;
    let mut current = if importer == "." { "" } else { importer };
    loop {
        if let Some(entry) = packages.get(&join(current, &format!("node_modules/{package}"))) {
            let alias = entry["name"].as_str().filter(|name| *name != package).map(str::to_owned);
            return Some((alias, version(entry["version"].as_str()?)?));
        }
        if current.is_empty() {
            return None;
        }
        current = current.rsplit_once('/').map_or("", |(parent, _)| parent);
    }
}

/// From a `pnpm-lock.yaml`: the importer's entry for `package` (`importers.<importer>.devDependencies.<package>`, its
/// `version`, or the version itself in older lockfiles), or a single project's at the top level.
fn pnpm(text: &str, importer: &str, package: &str) -> Option<(Option<String>, Version)> {
    let sections = ["dependencies", "devDependencies", "optionalDependencies"];
    let mut wanted: Vec<Vec<&str>> = Vec::new();
    for section in sections {
        wanted.push(vec!["importers", importer, section, package, "version"]);
        wanted.push(vec!["importers", importer, section, package]);
        if importer == "." {
            wanted.push(vec![section, package, "version"]);
            wanted.push(vec![section, package]);
        }
    }
    let found = scalars(text, &wanted)?;
    // `5.9.3(@types/node@22.0.0)`, an alias's `@typescript/native-preview@7.0.0-dev.1`, or a link.
    let found = found.trim_start_matches('/');
    let found = found.split('(').next().unwrap_or(found);
    match found.get(1..).and_then(|rest| rest.rfind('@')) {
        Some(index) => Some((Some(found[..=index].to_owned()), version(&found[index + 2..])?)),
        None => Some((None, version(found)?)),
    }
}

/// The value of the first of the `wanted` paths a YAML document's block mappings hold, read by indentation as pnpm
/// writes its lockfile.
fn scalars(text: &str, wanted: &[Vec<&str>]) -> Option<String> {
    let unquote = |text: &str| text.trim().trim_matches(['\'', '"']).to_owned();
    let mut parents: Vec<(usize, String)> = Vec::new();
    let mut best: Option<(usize, String)> = None;
    for line in text.lines() {
        let content = line.trim_start();
        if content.is_empty() || content.starts_with('#') || content.starts_with('-') {
            continue;
        }
        // A key may itself hold a colon only when quoted.
        let split = if content.starts_with(['\'', '"']) {
            content[1..].find(content[..1].chars().next()?).map(|end| end + 2)
        } else {
            content.find(':')
        };
        let Some(split) = split.filter(|split| content[*split..].starts_with(':')) else {
            continue;
        };
        let (key, value) = (unquote(&content[..split]), unquote(&content[split + 1..]));
        let indent = line.len() - content.len();
        while parents.last().is_some_and(|(column, _)| *column >= indent) {
            parents.pop();
        }
        if value.is_empty() {
            parents.push((indent, key));
            continue;
        }
        let path = parents.iter().map(|(_, key)| key.as_str()).chain([key.as_str()]);
        let path: Vec<&str> = path.collect();
        if let Some(rank) = wanted.iter().position(|candidate| *candidate == path)
            && best.as_ref().is_none_or(|(best, _)| rank < *best)
        {
            best = Some((rank, value));
        }
    }
    best.map(|(_, value)| value)
}

/// A resolved version, without its prerelease or build tag.
fn version(text: &str) -> Option<Version> {
    let mut parts = text.split(['-', '+']).next()?.split('.').map(|part| part.parse::<u64>().ok());
    Some([parts.next()??, parts.next()??, parts.next()??])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lockfile_resolves_the_version_the_importer_installs() {
        let pnpm_lock = concat!(
            "lockfileVersion: '9.0'\n",
            "importers:\n",
            "  .:\n",
            "    devDependencies:\n",
            "      typescript:\n",
            "        specifier: '>=5.4 <8'\n",
            "        version: 7.0.1\n",
            "      '@typescript/typescript6':\n",
            "        specifier: npm:@typescript/native-preview@^7\n",
            "        version: '@typescript/native-preview@7.0.0-dev.1'\n",
            "  packages/server:\n",
            "    dependencies:\n",
            "      '@nestjs/core':\n",
            "        specifier: ^9.0.0\n",
            "        version: 9.4.3(reflect-metadata@0.2.2)\n",
            "packages:\n",
            "  typescript@7.0.1:\n",
            "    resolution: {integrity: sha512-x}\n",
        );
        assert_eq!(pnpm(pnpm_lock, ".", "typescript"), Some((None, [7, 0, 1])));
        assert_eq!(
            pnpm(pnpm_lock, ".", "@typescript/typescript6"),
            Some((Some("@typescript/native-preview".to_owned()), [7, 0, 0]))
        );
        assert_eq!(pnpm(pnpm_lock, "packages/server", "@nestjs/core"), Some((None, [9, 4, 3])));
        assert_eq!(pnpm(pnpm_lock, "packages/server", "typescript"), None);
        // A lockfile of version 5 writes the version itself, at the top level for a single project.
        assert_eq!(
            pnpm("lockfileVersion: 5.4\ndevDependencies:\n  typescript: 4.9.5\n", ".", "typescript"),
            Some((None, [4, 9, 5]))
        );

        let npm_lock = r#"{"lockfileVersion": 3, "packages": {
            "node_modules/typescript": {"version": "5.9.3"},
            "packages/web/node_modules/typescript": {"name": "@typescript/native-preview", "version": "7.0.0-dev.1"}
        }}"#;
        assert_eq!(npm(npm_lock, "packages/api", "typescript"), Some((None, [5, 9, 3])));
        assert_eq!(
            npm(npm_lock, "packages/web", "typescript"),
            Some((Some("@typescript/native-preview".to_owned()), [7, 0, 0]))
        );
        assert_eq!(npm(npm_lock, ".", "react"), None);
    }
}
