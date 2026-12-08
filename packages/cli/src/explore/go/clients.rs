//! The client packages of an application module: the packages a module that is a program ([`Packages::program`])
//! offers other code to import. An application's importable packages are mostly its own machinery, shared between its
//! commands rather than published (a server's model runners, its store), so `go-public-api` reads only those that look
//! like its API. A package is one when any of [`RULES`] says so:
//!
//! - [`named_as_client`]: its directory is named as a client API is ([`CLIENT_NAMES`]: `api/`, `client/`, `sdk/`).
//! - [`documented_as_client`]: its package doc comment says it is a client (`Package api implements the client-side
//!   API`).
//! - [`imported_by_another_module`]: another module of the repository imports it.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

use super::packages::{Package, Packages, elsewhere};

/// Directory names of a package that holds an application's client API.
pub(super) const CLIENT_NAMES: [&str; 3] = ["api", "client", "sdk"];

/// Words in a package doc comment that say the package is a client.
const CLIENT_WORDS: [&str; 2] = ["client", "clients"];

/// Sources of other modules read for their imports at most.
const MOST_READ: usize = 2_000;

/// What the rules judge a package by, beside the package itself.
pub(super) struct Context {
    /// The import paths the repository's other modules import.
    imported: BTreeSet<String>,
}

impl Context {
    /// What the rules need to judge the packages of the module in `module` (`""` for the root) of the project at
    /// `project`: the imports of the Go sources among `files` that the module and the `modules` below it don't hold.
    pub(super) fn read(project: &Path, files: &[String], module: &str, modules: &[&str]) -> Self {
        let imported = files
            .iter()
            .filter(|file| elsewhere(file, module, modules))
            .take(MOST_READ)
            .filter_map(|file| std::fs::read_to_string(project.join(file)).ok())
            .flat_map(|text| imports(&text))
            .collect();
        Self { imported }
    }
}

/// A rule that says whether a package is part of an application's client API.
type Rule = fn(&Package, &Context) -> bool;

/// The rules [`clients`] applies, as the module documentation lists them.
const RULES: &[Rule] = &[named_as_client, documented_as_client, imported_by_another_module];

/// The client packages of the module in `module` whose `packages` these are: the directories, within the module, of
/// the importable packages any of [`RULES`] says are its client API, in order.
pub(super) fn clients(packages: &Packages, module: &str, context: &Context) -> Vec<String> {
    packages
        .importable_packages()
        .filter(|package| RULES.iter().any(|rule| rule(package, context)))
        .map(|package| within(&package.directory, module).to_owned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// `directory`, a project-relative path, within the module in `module`.
fn within<'a>(directory: &'a str, module: &str) -> &'a str {
    if module.is_empty() {
        return directory;
    }
    directory
        .strip_prefix(module)
        .map_or(directory, |rest| rest.trim_start_matches('/'))
}

/// The naming rule: the package's directory is named as a client API is ([`CLIENT_NAMES`]).
fn named_as_client(package: &Package, _: &Context) -> bool {
    package
        .directory
        .rsplit('/')
        .next()
        .is_some_and(|name| CLIENT_NAMES.contains(&name))
}

/// The documentation rule: the package's doc comment names it a client ([`CLIENT_WORDS`], as a word: `client-side`
/// counts, `clientele` doesn't).
fn documented_as_client(package: &Package, _: &Context) -> bool {
    package.doc.as_deref().is_some_and(|doc| {
        doc.split(|character: char| !character.is_alphanumeric())
            .any(|word| CLIENT_WORDS.contains(&word.to_ascii_lowercase().as_str()))
    })
}

/// The use rule: another module of the repository imports the package.
fn imported_by_another_module(package: &Package, context: &Context) -> bool {
    context.imported.contains(&package.import)
}

/// One import path, as a Go import declaration names it (`"example.com/app/api"`, `api "example.com/app/api"`).
static SPEC: LazyLock<Option<regex::Regex>> = LazyLock::new(|| regex::Regex::new(r#"^\s*(?:[\w.]+\s+)?"([^"\n]+)""#).ok());

/// The import paths a Go source file's import declarations name: `import "x"` and each line of `import ( … )`.
fn imports(text: &str) -> Vec<String> {
    let Some(spec) = SPEC.as_ref() else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut grouped = false;
    for line in text.lines().map(|line| line.split("//").next().unwrap_or_default().trim()) {
        if grouped {
            if line.starts_with(')') {
                grouped = false;
            } else {
                found.extend(spec.captures(line).map(|captured| captured[1].to_owned()));
            }
        } else if let Some(rest) = line.strip_prefix("import") {
            let rest = rest.trim_start();
            if let Some(group) = rest.strip_prefix('(') {
                grouped = !group.contains(')');
                found.extend(spec.captures(group).map(|captured| captured[1].to_owned()));
            } else {
                found.extend(spec.captures(rest).map(|captured| captured[1].to_owned()));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(files: &[(&str, &str)]) -> (tempfile::TempDir, Vec<String>) {
        let root = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        (root, files.iter().map(|(path, _)| (*path).to_owned()).collect())
    }

    #[test]
    fn import_declarations_name_their_paths() {
        let text = "package main\n\nimport \"fmt\"\nimport api \"example.com/app/api\"\nimport (\n\t\"os\" // the OS\n\t_ \"embed\"\n\tsdk \"example.com/app/sdk\"\n)\n\nvar s = \"import \\\"not/this\\\"\"\n";
        assert_eq!(imports(text), ["fmt", "example.com/app/api", "os", "embed", "example.com/app/sdk"]);
    }

    #[test]
    fn an_applications_client_packages_are_named_documented_or_imported_as_one() {
        let (root, files) = project(&[
            ("go.mod", "module example.com/app\n"),
            ("main.go", "package main\n"),
            ("api/client.go", "package api\n"),
            ("llm/server.go", "package llm\n"),
            ("runner/model/model.go", "package model\n"),
            (
                "pkg/remote/remote.go",
                "// Package remote is a client for the app's server.\npackage remote\n",
            ),
            (
                "pkg/clientele/list.go",
                "// Package clientele lists the people served.\npackage clientele\n",
            ),
            ("format/format.go", "package format\n"),
            ("internal/sdk/sdk.go", "package sdk\n"),
            ("plugins/go.mod", "module example.com/app/plugins\n"),
            ("plugins/main.go", "package main\n\nimport \"example.com/app/format\"\n"),
        ]);
        let modules = ["plugins"];
        let packages = Packages::read(root.path(), &files, "", &modules);
        let context = Context::read(root.path(), &files, "", &modules);
        // Named, documented and imported by the plugins module; never an internal one, whatever its name.
        assert_eq!(clients(&packages, "", &context), ["api", "format", "pkg/remote"]);
    }

    #[test]
    fn a_nested_modules_clients_are_within_it() {
        let (root, files) = project(&[
            ("go.mod", "module example.com/app\n"),
            ("cmd/tool/main.go", "package main\n\nimport \"example.com/app/server/store\"\n"),
            ("server/go.mod", "module example.com/app/server\n"),
            ("server/main.go", "package main\n"),
            ("server/client/client.go", "package client\n"),
            ("server/store/store.go", "package store\n"),
            ("server/engine/engine.go", "package engine\n"),
        ]);
        let modules = ["server"];
        let packages = Packages::read(root.path(), &files, "server", &modules);
        let context = Context::read(root.path(), &files, "server", &modules);
        assert_eq!(clients(&packages, "server", &context), ["client", "store"]);
    }
}
