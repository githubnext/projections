//! The version of a package a committed lockfile installs where the extractor resolves it: pnpm's `pnpm-lock.yaml`
//! and npm's `package-lock.json` (or `npm-shrinkwrap.json`). The lockfile that governs a directory is the nearest at or
//! above it in the repository, in the order the runner's own install chooses one; when that is another package
//! manager's (Bun's, Yarn's), nothing is resolved here.

use serde_json::Value;

use super::range::{self, Point};
use super::{Committed, ancestors, join};
use crate::runtime::JAVASCRIPT_LOCKFILES;

/// What the governing lockfile installs for a package.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Resolution {
    /// An entry for it, with the package it installs in its place when that is an alias, and its version as written
    /// and as read (none for a link or a path).
    Locked {
        lockfile: String,
        alias: Option<String>,
        written: String,
        version: Option<Point>,
    },
    /// No entry for it: no revision of this lockfile installs it.
    Missing { lockfile: String },
}

/// What the lockfile governing `directory` (project-relative, where the extractor resolves packages from) installs for
/// `package`, found as Node finds it from there: none when that lockfile isn't pnpm's or npm's, or can't be read. The
/// lockfile may be above the project, at the repository's root: its path is repository-relative.
pub(super) fn resolved(committed: &Committed, directory: &str, package: &str) -> Option<Resolution> {
    let (root, name) = ancestors(&join(&committed.prefix, directory)).into_iter().find_map(|ancestor| {
        JAVASCRIPT_LOCKFILES
            .iter()
            .find(|name| committed.repository_text(&join(&ancestor, name)).is_some())
            .map(|name| (ancestor.clone(), (*name).to_owned()))
    })?;
    let lockfile = join(&root, &name);
    let text = committed.repository_text(&lockfile)?;
    // Each directory from `directory` up to the lockfile's, relative to the lockfile's, within the project: the
    // extractor resolves packages no higher than the project's directory, wherever the lockfile is.
    let within = |ancestor: &String| {
        committed.prefix.is_empty() || *ancestor == committed.prefix || ancestor.starts_with(&format!("{}/", committed.prefix))
    };
    let directories: Vec<String> = ancestors(&join(&committed.prefix, directory))
        .into_iter()
        .filter(within)
        .filter_map(|ancestor| match ancestor.strip_prefix(root.as_str()) {
            Some(rest) if root.is_empty() || rest.is_empty() || rest.starts_with('/') => Some(rest.trim_start_matches('/').to_owned()),
            _ => None,
        })
        .collect();
    let found = match name.as_str() {
        "pnpm-lock.yaml" => pnpm(&text, &directories, package)?,
        "npm-shrinkwrap.json" | "package-lock.json" => npm(&text, &directories, package)?,
        _ => return None,
    };
    Some(match found {
        Some(written) => {
            let (alias, version) = reference(&written);
            Resolution::Locked {
                lockfile,
                alias: alias.filter(|alias| alias != package),
                version,
                written,
            }
        }
        None => Resolution::Missing { lockfile },
    })
}

/// From a `package-lock.json` of version 2 or 3: the first `<directory>/node_modules/<package>` entry from the nearest
/// directory up, following a link (a workspace's package, `file:`) to the entry of its target, as `name@version` for an
/// alias, or `link:<target>` when the target gives no version. Outer none when it has no `packages`.
fn npm(text: &str, directories: &[String], package: &str) -> Option<Option<String>> {
    let lock: Value = serde_json::from_str(projections_extractor_sdk::without_bom(text)).ok()?;
    let packages = lock["packages"].as_object()?;
    Some(directories.iter().find_map(|directory| {
        let mut entry = packages.get(&join(directory, &format!("node_modules/{package}")))?;
        if entry["link"] == true {
            let target = entry["resolved"].as_str().unwrap_or_default();
            match packages.get(target).filter(|target| target["version"].is_string()) {
                Some(found) => entry = found,
                None => return Some(format!("link:{target}")),
            }
        }
        let version = entry["version"].as_str()?;
        Some(match entry["name"].as_str() {
            Some(name) if name != package => format!("{name}@{version}"),
            _ => version.to_owned(),
        })
    }))
}

/// From a `pnpm-lock.yaml`: the entry for `package` of the nearest importer from the directory up
/// (`importers.<importer>.devDependencies.<package>`, its `version`, or the reference itself in older lockfiles), or a
/// single project's at the top level. Outer none when it isn't a pnpm lockfile.
fn pnpm(text: &str, directories: &[String], package: &str) -> Option<Option<String>> {
    if !text.lines().any(|line| line.starts_with("lockfileVersion:")) {
        return None;
    }
    let sections = ["dependencies", "devDependencies", "optionalDependencies"];
    let mut wanted: Vec<Vec<&str>> = Vec::new();
    for directory in directories {
        let importer = if directory.is_empty() { "." } else { directory.as_str() };
        for section in sections {
            wanted.push(vec!["importers", importer, section, package, "version"]);
            wanted.push(vec!["importers", importer, section, package]);
        }
    }
    // A single project's lockfile locks it at the top level, for the lockfile's own directory.
    if directories.iter().any(String::is_empty) {
        for section in sections {
            wanted.push(vec![section, package, "version"]);
            wanted.push(vec![section, package]);
        }
    }
    Some(scalars(text, &wanted))
}

/// A lockfile's reference to the version it installs, and the package it installs in its place when it is an alias:
/// `5.9.3`, with peers (`9.4.3(reflect-metadata@0.2.2)`, or `9.2.0_@nestjs+common@9.2.0` in pnpm's format 5), an alias
/// (`@typescript/native-preview@7.0.0-dev.1`; `/@typescript/native-preview@7.0.0` in pnpm's formats 6 to 8, and
/// `/@typescript/native-preview/7.0.0` in format 5), or a link, whose version isn't known.
fn reference(written: &str) -> (Option<String>, Option<Point>) {
    let written = written.split('(').next().unwrap_or(written);
    // Format 5 joins peers with `_`; later formats put them in parentheses.
    let unpeered = |text: &'_ str| text.split('_').next().unwrap_or(text).to_owned();
    let named = |text: &str| match text.get(1..).and_then(|rest| rest.rfind('@')) {
        Some(index) => (Some(text[..=index].to_owned()), range::exact(&text[index + 2..])),
        None => (None, None),
    };
    if let Some(path) = written.strip_prefix('/') {
        let path = unpeered(path);
        if path.get(1..).is_some_and(|rest| rest.contains('@')) {
            return named(&path);
        }
        let (name, version) = path.rsplit_once('/').unwrap_or(("", &path));
        return ((!name.is_empty()).then(|| name.to_owned()), range::exact(version));
    }
    if written.starts_with(|character: char| character.is_ascii_digit()) {
        return (None, range::exact(&unpeered(written)));
    }
    named(written)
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
        // A plain value ends where a comment begins; a quoted one at its closing quote.
        let raw = content[split + 1..].trim();
        let value = match raw.chars().next() {
            Some(quote @ ('\'' | '"')) => raw[1..].split(quote).next().unwrap_or_default().to_owned(),
            _ => raw.split(" #").next().unwrap_or(raw).trim().to_owned(),
        };
        let key = unquote(&content[..split]);
        let indent = line.len() - content.len();
        while parents.last().is_some_and(|(column, _)| *column >= indent) {
            parents.pop();
        }
        if value.is_empty() {
            parents.push((indent, key));
            continue;
        }
        let path: Vec<&str> = parents.iter().map(|(_, key)| key.as_str()).chain([key.as_str()]).collect();
        if let Some(rank) = wanted.iter().position(|candidate| *candidate == path)
            && best.as_ref().is_none_or(|(best, _)| rank < *best)
        {
            best = Some((rank, value));
        }
    }
    best.map(|(_, value)| value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn directories(list: &[&str]) -> Vec<String> {
        list.iter().map(|directory| (*directory).to_owned()).collect()
    }

    #[test]
    fn a_lockfile_resolves_the_version_installed_where_the_extractor_resolves_it() {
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
        let server = directories(&["packages/server/src", "packages/server", "packages", ""]);
        assert_eq!(
            pnpm(pnpm_lock, &server, "@nestjs/core"),
            Some(Some("9.4.3(reflect-metadata@0.2.2)".to_owned()))
        );
        // Not the server's own, so the root's, as Node finds it.
        assert_eq!(pnpm(pnpm_lock, &server, "typescript"), Some(Some("7.0.1".to_owned())));
        assert_eq!(pnpm(pnpm_lock, &server, "react"), Some(None));
        assert_eq!(pnpm("", &server, "typescript"), None);
        // A comment after a value isn't part of it.
        let commented =
            "lockfileVersion: '9.0'\nimporters:\n  .:\n    devDependencies:\n      typescript:\n        version: 7.0.1 # native compiler\n";
        assert_eq!(pnpm(commented, &directories(&[""]), "typescript"), Some(Some("7.0.1".to_owned())));
        // A lockfile of format 5 writes the reference itself, at the top level for a single project.
        let five = "lockfileVersion: 5.4\ndependencies:\n  '@nestjs/core': 9.2.0_@nestjs+common@9.2.0\n  ts: /@typescript/native-preview/7.0.0_x\n";
        assert_eq!(
            pnpm(five, &directories(&[""]), "@nestjs/core"),
            Some(Some("9.2.0_@nestjs+common@9.2.0".to_owned()))
        );

        let native = Some("@typescript/native-preview".to_owned());
        assert_eq!(reference("9.4.3(reflect-metadata@0.2.2)"), (None, Some([9, 4, 3, 1])));
        assert_eq!(reference("9.2.0_@nestjs+common@9.2.0"), (None, Some([9, 2, 0, 1])));
        assert_eq!(
            reference("@typescript/native-preview@7.0.0-dev.1"),
            (native.clone(), Some([7, 0, 0, 0]))
        );
        assert_eq!(
            reference("/@typescript/native-preview@7.0.0(x@1.0.0)"),
            (native.clone(), Some([7, 0, 0, 1]))
        );
        assert_eq!(reference("/@typescript/native-preview/7.0.0_x@1.0.0"), (native, Some([7, 0, 0, 1])));
        assert_eq!(reference("/typescript/5.9.3"), (Some("typescript".to_owned()), Some([5, 9, 3, 1])));
        assert_eq!(reference("link:../ts"), (None, None));

        // npm: the importer's own node_modules first, then each directory's above it.
        let npm_lock = r#"{"lockfileVersion": 3, "packages": {
            "node_modules/typescript": {"version": "5.9.3"},
            "packages/web/node_modules/typescript": {"name": "@typescript/native-preview", "version": "7.0.0-dev.1"},
            "packages/linked/node_modules/typescript": {"resolved": "vendor/typescript", "link": true},
            "vendor/typescript": {"name": "typescript", "version": "6.0.2"},
            "packages/bare/node_modules/typescript": {"resolved": "vendor/bare", "link": true},
            "vendor/bare": {}
        }}"#;
        // A link is its target's version; a target without one is linked, at a version not known.
        assert_eq!(
            npm(npm_lock, &directories(&["packages/linked", "packages", ""]), "typescript"),
            Some(Some("6.0.2".to_owned()))
        );
        assert_eq!(
            npm(npm_lock, &directories(&["packages/bare", "packages", ""]), "typescript"),
            Some(Some("link:vendor/bare".to_owned()))
        );
        assert_eq!(
            npm(npm_lock, &directories(&["packages/api", "packages", ""]), "typescript"),
            Some(Some("5.9.3".to_owned()))
        );
        assert_eq!(
            npm(npm_lock, &directories(&["packages/web", "packages", ""]), "typescript"),
            Some(Some("@typescript/native-preview@7.0.0-dev.1".to_owned()))
        );
        assert_eq!(npm(npm_lock, &directories(&[""]), "react"), Some(None));
        assert_eq!(npm("{}", &directories(&[""]), "react"), None);
    }
}
