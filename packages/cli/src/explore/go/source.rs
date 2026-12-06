//! Whether a root module is a program or a library, from its Go sources' package clauses.

use std::path::Path;

/// Whether the root module of the project at `project` is a program rather than a library: its root package is
/// `main`, or each of its packages is `main` or internal. `files` are the project's files and `nested` the directories
/// of the modules below the root, whose files aren't the root module's.
pub(super) fn program(project: &Path, files: &[String], nested: &[&str]) -> bool {
    let sources: Vec<&String> = files
        .iter()
        .filter(|file| file.ends_with(".go") && !file.ends_with("_test.go"))
        // The Go tool ignores a file whose name starts with `_` or `.`.
        .filter(|file| !file.rsplit('/').next().is_some_and(|name| name.starts_with(['_', '.'])))
        .filter(|file| !nested.iter().any(|module| file.starts_with(&format!("{module}/"))))
        .collect();
    let package = |file: &String| package(&std::fs::read_to_string(project.join(file)).ok()?);
    if sources
        .iter()
        .filter(|file| !file.contains('/'))
        .any(|file| package(file).as_deref() == Some("main"))
    {
        return true;
    }
    !sources
        .iter()
        .filter(|file| !file.split('/').any(|segment| segment == "internal"))
        .any(|file| package(file).is_some_and(|name| name != "main"))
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
