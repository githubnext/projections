//! What the extractor's own code, run from a copy of the definition's own files, may load through the `node_modules`
//! lent to that copy, read from its source without running it: the packages its Node modules import by name (those
//! its command runs, those they import by relative path, and any its command evaluates or preloads), what those
//! packages depend on, and whether it may run an executable through a lent `.bin`. A module the extractor loads from
//! `request.repository.root` resolves its imports where it is, in the examined revision, never through the copy, so
//! it isn't read.

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::LazyLock,
};

use serde_json::Value;

use crate::runtime::{
    constants::{MOST_READ_MANIFESTS, MOST_SCANNED_OWN_FILES},
    lending::Via,
    scope::within,
};

/// The extensions of the sources Node loads as modules, directly or through a TypeScript loader (`tsx`).
const NODE_SOURCES: [&str; 8] = [".js", ".mjs", ".cjs", ".jsx", ".ts", ".mts", ".cts", ".tsx"];

/// Declaration files, which name types and are never loaded.
const DECLARATIONS: [&str; 3] = [".d.ts", ".d.mts", ".d.cts"];

/// The TypeScript source a TypeScript loader also resolves an import of a JavaScript file to (`./model.js` to
/// `./model.ts`).
const TYPESCRIPT_FOR: [(&str, &str); 4] = [(".js", ".ts"), (".js", ".tsx"), (".mjs", ".mts"), (".cjs", ".cts")];

/// The programs that run a package's executable by name, putting `node_modules/.bin` on `PATH`.
const PACKAGE_RUNNERS: [&str; 7] = ["npx", "pnpx", "bunx", "npm", "pnpm", "yarn", "bun"];

/// Node's options whose value is code it runs (`node -e "require('x')"`).
const INLINE_CODE: [&str; 4] = ["-e", "--eval", "-p", "--print"];

/// Node's options whose value is a module it loads first (`node --import tsx`).
const PRELOADS: [&str; 5] = ["-r", "--require", "--import", "--loader", "--experimental-loader"];

/// The fields of a package's manifest naming the packages it may import.
const DEPENDENCY_FIELDS: [&str; 3] = ["dependencies", "optionalDependencies", "peerDependencies"];

/// A string in code that starts with a package runner's name (`'npx'`, `"yarn strapi"`), or names a `.bin` directory
/// (`node_modules/.bin`, `'.bin'`): how code runs a package's executable.
static RUNS_EXECUTABLES: LazyLock<Option<regex::Regex>> = LazyLock::new(|| {
    regex::Regex::new(&format!(
        r#"['"`](?:{})\b|node_modules[/\\]\.bin\b|['"`]\.bin['"`/\\]"#,
        PACKAGE_RUNNERS.join("|")
    ))
    .ok()
});

/// What the extractor's own code may load through the lent `node_modules` ([`read`]).
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Loaded {
    /// The packages its Node modules import by name (`@scope/name`, `name`), and those they depend on, as installed.
    packages: BTreeSet<String>,
    /// Whether it may run an executable through a lent `.bin`: its command or its code names a package runner or
    /// `.bin`.
    executables: bool,
}

impl Loaded {
    /// Whether a lent workspace package `name`, which may load the working tree's source `how` ([`Via`]), is one this
    /// code loads: one it imports, or one a package it imports depends on.
    pub(super) fn loads(&self, how: Via, name: &str) -> bool {
        match how {
            Via::Unheld | Via::Installed => self.packages.contains(name),
            Via::Executable => self.executables,
        }
    }
}

/// What the extractor of `definition`, its own code `code` ([`super::extractor_code`]), may load through the
/// `node_modules` lent to the copy at `copy`, which holds `files` (repository-relative). Its modules are those of its
/// own code and those they import by relative path; a program with no Node module of its own (a Python extractor) may
/// run any of the copy's. `None` when that can't be told from its source: a module imports or requires one it computes
/// (`import(name)`), a module can't be read, or there are more modules or manifests than are read.
pub(super) fn read(copy: &Path, files: &[String], definition: &Value, code: &[String]) -> Option<Loaded> {
    let command: Vec<&str> = definition["extractor"]["command"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mut reading = Reading {
        copy,
        listed: files.iter().map(String::as_str).collect(),
        read: BTreeSet::new(),
        pending: files
            .iter()
            .filter(|file| node_source(file) && within(code, file))
            .cloned()
            .collect(),
        imported: Vec::new(),
        executables: command.iter().any(|argument| runs_executables(argument)),
    };
    let options = node_options(&command);
    let own_modules = !reading.pending.is_empty() || !options.is_empty();
    for option in options {
        match option {
            NodeOption::Code(text) => reading.source("", text)?,
            NodeOption::Preload(specifier) => reading.specifier("", specifier),
        }
    }
    if !own_modules {
        reading.pending = files.iter().filter(|file| node_source(file)).cloned().collect();
    }
    while let Some(file) = reading.pending.pop() {
        if !reading.read.insert(file.clone()) {
            continue;
        }
        if reading.read.len() > MOST_SCANNED_OWN_FILES {
            return None;
        }
        let bytes = fs::read(copy.join(&file)).ok()?;
        reading.source(&file, &String::from_utf8_lossy(&bytes))?;
    }
    // The extractor's other code (a Python program) may run a package's executable too.
    for file in files.iter().filter(|file| !node_source(file) && within(code, file)) {
        if let Ok(bytes) = fs::read(copy.join(file)) {
            reading.executables |= runs(&String::from_utf8_lossy(&bytes));
        }
    }
    Some(Loaded {
        packages: dependencies(reading.imported)?,
        executables: reading.executables,
    })
}

/// The extractor's modules being read: those read and those to read (repository-relative, in the copy), and the
/// packages they import by name, each with the directory it is imported from.
struct Reading<'a> {
    copy: &'a Path,
    listed: BTreeSet<&'a str>,
    read: BTreeSet<String>,
    pending: Vec<String>,
    imported: Vec<(PathBuf, String)>,
    executables: bool,
}

impl Reading<'_> {
    /// Reads `text`, the module `file` (`""` for code the command runs, which imports from the copy's root). `None`
    /// when it imports a module it computes.
    fn source(&mut self, file: &str, text: &str) -> Option<()> {
        self.executables |= runs(text);
        if crate::explore::computed_imports(text) {
            return None;
        }
        for specifier in crate::explore::specifiers(text) {
            self.specifier(file, &specifier);
        }
        Some(())
    }

    /// Notes what `file` imports with `specifier`: a module of the copy, by relative path, to read, or a package.
    fn specifier(&mut self, file: &str, specifier: &str) {
        let directory = parent(file);
        if specifier.starts_with('.') {
            if let Some(module) = self.module(directory, specifier) {
                self.pending.push(module);
            }
        } else if let Some(name) = package(specifier) {
            self.imported.push((self.copy.join(directory), name));
        }
    }

    /// The copy's module that `specifier`, relative to `directory`, resolves to, as Node or a TypeScript loader tries
    /// it: the file, with a source's extension, its directory's index, or the TypeScript source for a JavaScript one.
    fn module(&self, directory: &str, specifier: &str) -> Option<String> {
        let path = joined(directory, specifier)?;
        let extended = NODE_SOURCES.iter().map(|extension| format!("{path}{extension}"));
        let indexes = NODE_SOURCES.iter().map(|extension| format!("{path}/index{extension}"));
        let typescript = TYPESCRIPT_FOR
            .iter()
            .filter_map(|(javascript, typescript)| Some(format!("{}{typescript}", path.strip_suffix(javascript)?)));
        std::iter::once(path.clone())
            .chain(extended)
            .chain(indexes)
            .chain(typescript)
            .find(|candidate| self.listed.contains(candidate.as_str()))
    }
}

/// What the command evaluates or preloads, through Node's options ([`INLINE_CODE`], [`PRELOADS`]), each followed by
/// its value or given it after `=`.
fn node_options<'a>(command: &[&'a str]) -> Vec<NodeOption<'a>> {
    let option = |flag: &str, value: &'a str| {
        if INLINE_CODE.contains(&flag) {
            Some(NodeOption::Code(value))
        } else if PRELOADS.contains(&flag) {
            Some(NodeOption::Preload(value))
        } else {
            None
        }
    };
    let mut options = Vec::new();
    for (index, argument) in command.iter().enumerate().skip(1) {
        let attached = argument.strip_prefix("--").and_then(|_| argument.split_once('='));
        if let Some((flag, value)) = attached {
            options.extend(option(flag, value));
        } else if let Some(value) = command.get(index + 1) {
            options.extend(option(argument, value));
        }
    }
    options
}

/// Code the command runs, or a module it loads first.
enum NodeOption<'a> {
    Code(&'a str),
    Preload(&'a str),
}

/// The names of `imported`, the packages imported by name from a directory, and of every package they depend on, as
/// installed where Node finds each. `None` when there are more manifests than are read.
fn dependencies(imported: Vec<(PathBuf, String)>) -> Option<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    let mut manifests = BTreeSet::new();
    let mut pending = imported;
    while let Some((from, name)) = pending.pop() {
        names.insert(name.clone());
        let Some(package) = installed(&from, &name) else {
            continue;
        };
        if !manifests.insert(package.clone()) {
            continue;
        }
        if manifests.len() > MOST_READ_MANIFESTS {
            return None;
        }
        let Some(manifest) = fs::read(package.join("package.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        else {
            continue;
        };
        let depended = DEPENDENCY_FIELDS
            .iter()
            .filter_map(|field| manifest[*field].as_object())
            .flat_map(|dependencies| dependencies.keys());
        pending.extend(depended.map(|dependency| (package.clone(), dependency.clone())));
    }
    Some(names)
}

/// Where Node finds the package `name` imported from the directory `from`: the first `node_modules` holding it, in
/// that directory or above it, followed through any link.
fn installed(from: &Path, name: &str) -> Option<PathBuf> {
    from.ancestors()
        .map(|directory| directory.join("node_modules").join(name))
        .find(|package| package.join("package.json").is_file())
        .and_then(|package| fs::canonicalize(package).ok())
}

/// Whether `file` is a source Node loads as a module.
fn node_source(file: &str) -> bool {
    NODE_SOURCES.iter().any(|extension| file.ends_with(extension)) && !DECLARATIONS.iter().any(|extension| file.ends_with(extension))
}

/// Whether code `text` may run a package's executable ([`RUNS_EXECUTABLES`]).
fn runs(text: &str) -> bool {
    RUNS_EXECUTABLES.as_ref().is_none_or(|runs| runs.is_match(text))
}

/// Whether a command's `argument` runs a package's executable: a package runner, or a path through `.bin`.
fn runs_executables(argument: &str) -> bool {
    let program = Path::new(argument)
        .file_stem()
        .map(|stem| stem.to_string_lossy())
        .unwrap_or_default();
    PACKAGE_RUNNERS.contains(&program.as_ref()) || argument.split(['/', '\\']).any(|part| part == ".bin")
}

/// The directory holding `file` (repository-relative), `""` at the root.
fn parent(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(directory, _)| directory)
}

/// `specifier` (relative) joined to `directory`, its `.` and `..` resolved; `None` above the root.
fn joined(directory: &str, specifier: &str) -> Option<String> {
    let mut parts: Vec<&str> = directory.split('/').filter(|part| !part.is_empty()).collect();
    for part in specifier.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// The package a bare `specifier` names (`@scope/name/feature` is `@scope/name`); `None` for a relative or absolute
/// path, a subpath import (`#internal`), a URL or a `node:` built-in.
fn package(specifier: &str) -> Option<String> {
    if specifier.starts_with(['.', '/', '\\', '#']) || specifier.contains(':') {
        return None;
    }
    let parts = if specifier.starts_with('@') { 2 } else { 1 };
    let name: Vec<&str> = specifier.split('/').take(parts).collect();
    (name.len() == parts).then(|| name.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// What [`read`] makes of a copy holding `files` (path and text), its extractor run by `command`.
    fn loaded(files: &[(&str, &str)], command: Value) -> Option<Loaded> {
        let copy = tempfile::tempdir().unwrap();
        for (path, text) in files {
            fs::create_dir_all(copy.path().join(path).parent().unwrap()).unwrap();
            fs::write(copy.path().join(path), text).unwrap();
        }
        let definition = json!({"extractor": {"command": command}});
        let code = super::super::extractor_code(&definition);
        let listed: Vec<String> = files
            .iter()
            .map(|(path, _)| (*path).to_owned())
            .filter(|path| !path.contains("node_modules"))
            .collect();
        read(copy.path(), &listed, &definition, &code)
    }

    fn packages(loaded: Option<Loaded>) -> Vec<String> {
        loaded.unwrap().packages.into_iter().collect()
    }

    #[test]
    fn only_the_packages_its_modules_import_by_name_are_loaded() {
        let extractor = "import {readFileSync} from 'node:fs'
import path from 'path'
import {extract} from '@githubnext/projections-sdk/extractor'
import {helper} from './lib/helper.js'
// import '@acme/commented'
const project = path.join(JSON.parse(readFileSync(0, 'utf8')).repository.root, 'src/index.mjs')
const loaded = await import(pathToFileURL(project).href)
";
        let found = loaded(
            &[
                (".projections/extract.mjs", extractor),
                (".projections/lib/helper.ts", "export * from '@acme/model/feature'\n"),
                (".projections/other.mjs", "import '@acme/unrelated'\nawait import(name)\n"),
                (".projections/README.md", "Run it with `yarn projections` in the Yarn workspace.\n"),
                (".projections/types.d.ts", "import type {A} from '@acme/types'\n"),
            ],
            json!(["node", ".projections/extract.mjs"]),
        )
        .unwrap();
        assert!(found.loads(Via::Unheld, "@acme/model") && found.loads(Via::Installed, "@githubnext/projections-sdk"));
        assert!(!found.loads(Via::Unheld, "@acme/unrelated") && !found.loads(Via::Unheld, "@acme/commented"));
        assert!(!found.loads(Via::Executable, "@acme/model"));
    }

    #[test]
    fn what_the_packages_it_imports_depend_on_is_loaded() {
        let found = loaded(
            &[
                ("tools/extract.mjs", "import {kind} from 'items-sdk'\n"),
                (
                    "node_modules/items-sdk/package.json",
                    r#"{"name": "items-sdk", "dependencies": {"items-label": "*"}}"#,
                ),
                (
                    "node_modules/items-label/package.json",
                    r#"{"peerDependencies": {"@acme/core": "*"}}"#,
                ),
            ],
            json!(["node", "tools/extract.mjs"]),
        );
        assert_eq!(packages(found), ["@acme/core", "items-label", "items-sdk"]);
    }

    #[test]
    fn what_its_command_evaluates_or_preloads_is_loaded() {
        let setup = ("tools/setup.cjs", "require('items-kind')\n");
        let extract = ("tools/extract.mjs", "export {}\n");
        let commands = [
            (json!(["node", "-e", "require('items-label')"]), "items-label"),
            (json!(["node", "--import=items-hook", "tools/extract.mjs"]), "items-hook"),
            (json!(["node", "-r", "./tools/setup.cjs", "tools/extract.mjs"]), "items-kind"),
        ];
        for (command, package) in commands {
            assert_eq!(packages(loaded(&[setup, extract], command.clone())), [package], "{command}");
        }
        assert_eq!(loaded(&[extract], json!(["node", "-e", "require(name)"])), None);
    }

    #[test]
    fn a_program_with_no_node_module_of_its_own_may_load_any() {
        let found = loaded(
            &[
                (".projections/extract.py", "import subprocess\n"),
                (".projections/helper.mjs", "import '@acme/model'\n"),
            ],
            json!(["python3", ".projections/extract.py"]),
        );
        assert_eq!(packages(found), ["@acme/model"]);
    }

    #[test]
    fn a_package_runner_in_its_command_or_code_may_run_executables() {
        let spawns = (
            ".projections/extract.mjs",
            "import {spawnSync} from 'node:child_process'\nspawnSync('npx', ['tool'])\n",
        );
        assert!(loaded(&[spawns], json!(["node", ".projections/extract.mjs"])).unwrap().executables);
        let plain = (".projections/extract.mjs", "export {}\n");
        for command in [
            json!(["npx", "tsx", ".projections/extract.mjs"]),
            json!(["node_modules/.bin/tsx", "x"]),
        ] {
            assert!(loaded(&[plain], command).unwrap().executables);
        }
        let script = (".projections/extract.py", "import subprocess\nsubprocess.run(['yarn', 'tool'])\n");
        assert!(
            loaded(&[script], json!(["python3", ".projections/extract.py"]))
                .unwrap()
                .executables
        );
        assert!(!loaded(&[plain], json!(["node", ".projections/extract.mjs"])).unwrap().executables);
    }

    #[test]
    fn a_computed_import_cannot_be_read() {
        for text in ["const m = await import(name)\n", "const m = require('items-' + name)\n"] {
            assert_eq!(loaded(&[("tools/extract.cjs", text)], json!(["node", "tools/extract.cjs"])), None);
        }
    }
}
