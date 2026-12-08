//! A Go module's packages, from its sources' package clauses, and which of them other modules can import: those that
//! are neither commands (`package main`) nor internal (under a directory named `internal`, which only the tree above
//! it may import). These are the packages `go-public-api` reads.

use std::path::Path;

/// What a package is, to the modules that would import it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// A command, `package main`, which nothing imports.
    Command,
    /// A package under an `internal` directory, which only the tree above that directory may import.
    Internal,
    /// A package other modules may import.
    Importable,
}

/// One package: its directory, relative to the project (`""` for the project's own), and what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Package {
    pub directory: String,
    pub kind: Kind,
}

/// A module's packages ([`Packages::read`]).
#[derive(Clone, Debug, Default)]
pub(super) struct Packages(Vec<Package>);

impl Packages {
    /// The packages of the root module of the project at `project`, from its Go `files` (each project's files, so
    /// those of other languages are passed over). `nested` are the directories of the modules below the root, whose
    /// files aren't the root module's. A package is named by the first of its sources the build doesn't always
    /// ignore.
    pub fn read(project: &Path, files: &[String], nested: &[&str]) -> Self {
        let mut packages: Vec<Package> = Vec::new();
        for file in files.iter().filter(|file| source(file, nested)) {
            let directory = file.rsplit_once('/').map_or("", |(directory, _)| directory);
            if packages.iter().any(|package| package.directory == directory) {
                continue;
            }
            let Some(name) = std::fs::read_to_string(project.join(file)).ok().and_then(|text| package(&text)) else {
                continue;
            };
            packages.push(Package {
                directory: directory.to_owned(),
                kind: kind(directory, &name),
            });
        }
        Self(packages)
    }

    /// Whether the root module is a program rather than a library: its root package is a command, or none of its
    /// packages is importable (only commands, such as `cmd/` ones, and internal packages).
    pub fn program(&self) -> bool {
        self.0
            .iter()
            .any(|package| package.directory.is_empty() && package.kind == Kind::Command)
            || !self.0.iter().any(|package| package.kind == Kind::Importable)
    }
}

/// Whether `file` is one of the root module's Go sources the build reads: a `.go` file, not a test, not one the Go
/// tool ignores (its name starts with `_` or `.`), and not in a module `nested` below the root.
fn source(file: &str, nested: &[&str]) -> bool {
    file.ends_with(".go")
        && !file.ends_with("_test.go")
        && !file.rsplit('/').next().is_some_and(|name| name.starts_with(['_', '.']))
        && !nested.iter().any(|module| file.starts_with(&format!("{module}/")))
}

/// What the package `name` in `directory` is: a command when it is `main`, else internal when any directory on its
/// path is named `internal`, else importable.
fn kind(directory: &str, name: &str) -> Kind {
    if name == "main" {
        Kind::Command
    } else if directory.split('/').any(|segment| segment == "internal") {
        Kind::Internal
    } else {
        Kind::Importable
    }
}

/// The package a Go source file declares, after any comments; `None` for one the build always ignores (a constraint of
/// `ignore` alone, as a generator's `package main` beside a library has).
fn package(text: &str) -> Option<String> {
    let mut rest = text;
    loop {
        rest = rest.trim_start();
        if let Some(comment) = rest.strip_prefix("//") {
            let (line, next) = comment.split_once('\n').unwrap_or((comment, ""));
            let constraint = line.strip_prefix("go:build").or_else(|| line.trim_start().strip_prefix("+build"));
            if constraint.is_some_and(|expression| expression.trim() == "ignore") {
                return None;
            }
            rest = next;
        } else if let Some(comment) = rest.strip_prefix("/*") {
            rest = comment.split_once("*/").map_or("", |(_, next)| next);
        } else {
            break;
        }
    }
    let name = rest.strip_prefix("package")?.strip_prefix([' ', '\t'])?.trim_start();
    let end = name
        .find(|character: char| !(character.is_alphanumeric() || character == '_'))
        .unwrap_or(name.len());
    Some(name[..end].to_owned()).filter(|name| !name.is_empty())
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

    fn program(project: &Path, files: &[String], nested: &[&str]) -> bool {
        Packages::read(project, files, nested).program()
    }

    #[test]
    fn packages_are_commands_internal_or_importable() {
        let (root, files) = project(&[
            ("main.go", "package main\n"),
            ("api/types.go", "package api\n"),
            ("api/types_test.go", "package api_test\n"),
            ("server/internal/store/store.go", "package store\n"),
            ("internal/x.go", "package x\n"),
            ("cmd/tool/main.go", "// Command tool.\npackage main\n"),
            ("README.md", "package readme\n"),
        ]);
        let found = Packages::read(root.path(), &files, &[]).0;
        let kinds: Vec<(&str, Kind)> = found.iter().map(|package| (package.directory.as_str(), package.kind)).collect();
        assert_eq!(
            kinds,
            [
                ("", Kind::Command),
                ("api", Kind::Importable),
                ("server/internal/store", Kind::Internal),
                ("internal", Kind::Internal),
                ("cmd/tool", Kind::Command),
            ]
        );
    }

    #[test]
    fn a_root_package_main_or_only_commands_is_a_program() {
        let (root, files) = project(&[
            ("main.go", "// Command server.\npackage main\n"),
            ("pkg/util/util.go", "package util\n"),
        ]);
        assert!(program(root.path(), &files, &[]));
        let (root, files) = project(&[("cmd/a/main.go", "package main\n"), ("internal/store/store.go", "package store\n")]);
        assert!(program(root.path(), &files, &[]));
        // Files the Go tool ignores don't count.
        let (root, files) = project(&[
            ("lib.go", "package lib\n"),
            ("_generate.go", "package main\n"),
            (".x.go", "package main\n"),
        ]);
        assert!(!program(root.path(), &files, &[]));
        // A package under cmd/ that isn't a command is importable.
        let (root, files) = project(&[("cmd/a/main.go", "package main\n"), ("cmd/shared/shared.go", "package shared\n")]);
        assert!(!program(root.path(), &files, &[]));
        // A library's packages in a module below the root are that module's.
        let (root, files) = project(&[("cmd/a/main.go", "package main\n"), ("pkg/util/util.go", "package util\n")]);
        assert!(!program(root.path(), &files, &[]));
        assert!(program(root.path(), &files, &["pkg"]));
    }

    #[test]
    fn the_package_clause_follows_comments() {
        assert_eq!(package("package\tlib\n").as_deref(), Some("lib"));
        assert_eq!(package("/*\npackage main\n*/\npackage lib // a library\n").as_deref(), Some("lib"));
        assert_eq!(
            package("// Copyright\n\n//go:build linux\n\npackage lib;\n").as_deref(),
            Some("lib")
        );
        assert_eq!(package("//go:build ignore\n\npackage main\n"), None);
        assert_eq!(package("// +build ignore\n\npackage main\n"), None);
        assert_eq!(package("//go:build !ignore\npackage main\n").as_deref(), Some("main"));
        // A constraint that `ignore` is only one operand of may include the file.
        assert_eq!(package("//go:build linux || ignore\npackage lib\n").as_deref(), Some("lib"));
        assert_eq!(package("// +build linux ignore\npackage lib\n").as_deref(), Some("lib"));
        assert_eq!(package("packages main\n"), None);
    }
}
