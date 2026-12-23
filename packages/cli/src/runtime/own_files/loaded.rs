//! What the extractor's own code, run from a copy of the definition's own files, may load through the `node_modules`
//! lent to that copy, read from its source without running it: where the packages its Node modules import resolve
//! (those its command runs, those they import by path, and code its command evaluates or preloads), and those they
//! depend on, and whether it may run an executable through a lent `.bin`. A module the extractor loads from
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

/// A package runner's subcommands that come before the executable it runs (`npm exec tsx`).
const RUNNER_SUBCOMMANDS: [&str; 4] = ["exec", "dlx", "x", "run"];

/// Node's options whose value is code it runs (`node -e "require('x')"`).
const INLINE_CODE: [&str; 5] = ["-e", "--eval", "-p", "--print", "-pe"];

/// Node's options whose value is a module it loads first (`node --import tsx`).
const PRELOADS: [&str; 5] = ["-r", "--require", "--import", "--loader", "--experimental-loader"];

/// Node's short options whose value may be attached (`-ritems-hook`).
const ATTACHED: [&str; 3] = ["-e", "-p", "-r"];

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
    /// Where the packages its Node modules import, and those they depend on, are, as Node finds them: repository-relative
    /// (`packages/core` for a workspace package's source, whether the working tree's or the copy's).
    packages: BTreeSet<String>,
    /// Whether it may run an executable through a lent `.bin`: its command or its code names a package runner or
    /// `.bin`.
    executables: bool,
}

impl Loaded {
    /// Whether a lent workspace package whose source is at `path` (repository-relative), which may load the working
    /// tree's source `how` ([`Via`]), is one this code loads: one it imports, or one a package it imports depends on.
    pub(super) fn loads(&self, how: Via, path: &str) -> bool {
        match how {
            Via::Unheld | Via::Installed => self.packages.contains(path),
            Via::Executable => self.executables,
        }
    }
}

/// What the extractor of `definition`, its own code `code` ([`super::extractor_code`]), may load through the
/// `node_modules` lent to the copy at `copy` of the repository at `repository`, which holds `files`
/// (repository-relative) and runs it in `project` (the project's directory, repository-relative). Its modules are
/// those of its own code and those they import by path; a program with no Node module of its own (a Python extractor)
/// may run any of the copy's, as may a module that imports a file URL or a path that can't be resolved. `None` when
/// that can't be told from its source: a module imports or requires one it computes (`import(name)`), a module can't
/// be read, or there are more modules or manifests than are read.
pub(super) fn read(repository: &Path, copy: &Path, files: &[String], project: &str, definition: &Value, code: &[String]) -> Option<Loaded> {
    let command: Vec<&str> = definition["extractor"]["command"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mut reading = Reading {
        copy,
        listed: files.iter().map(String::as_str).collect(),
        modules: files.iter().filter(|file| node_source(file)).cloned().collect(),
        widened: false,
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
    if reading.pending.is_empty() && options.is_empty() {
        reading.any_module();
    }
    for option in options {
        match option {
            NodeOption::Code(text) => reading.source(project, text)?,
            NodeOption::Preload(specifier) => reading.specifier(project, specifier),
        }
    }
    while let Some(file) = reading.pending.pop() {
        if !reading.read.insert(file.clone()) {
            continue;
        }
        if reading.read.len() > MOST_SCANNED_OWN_FILES {
            return None;
        }
        let bytes = fs::read(copy.join(&file)).ok()?;
        reading.source(parent(&file), &String::from_utf8_lossy(&bytes))?;
    }
    // The extractor's other code (a Python program) may run a package's executable too.
    for file in files.iter().filter(|file| !node_source(file) && within(code, file)) {
        if let Ok(bytes) = fs::read(copy.join(file)) {
            reading.executables |= runs(&String::from_utf8_lossy(&bytes));
        }
    }
    let roots: Vec<PathBuf> = [repository, copy].iter().filter_map(|root| fs::canonicalize(root).ok()).collect();
    let packages = dependencies(reading.imported)?
        .iter()
        .filter_map(|package| {
            let relative = roots.iter().find_map(|root| package.strip_prefix(root).ok())?;
            Some(relative.to_string_lossy().replace('\\', "/"))
        })
        .collect();
    Some(Loaded {
        packages,
        executables: reading.executables,
    })
}

/// The extractor's modules being read: the copy's modules (repository-relative), whether all of them are to be read,
/// those read and those to read, and the packages they import by name, each with the directory it is imported from.
struct Reading<'a> {
    copy: &'a Path,
    listed: BTreeSet<&'a str>,
    modules: Vec<String>,
    widened: bool,
    read: BTreeSet<String>,
    pending: Vec<String>,
    imported: Vec<(PathBuf, String)>,
    executables: bool,
}

impl Reading<'_> {
    /// Reads `text`, a module (or code the command runs) in `directory` (repository-relative). `None` when it imports
    /// a module it computes.
    fn source(&mut self, directory: &str, text: &str) -> Option<()> {
        self.executables |= runs(text);
        if crate::explore::computed_imports(text) {
            return None;
        }
        if crate::explore::file_url_imports(text) {
            self.any_module();
        }
        for specifier in crate::explore::specifiers(text) {
            self.specifier(directory, &specifier);
        }
        Some(())
    }

    /// Notes what code in `directory` imports with `specifier`: a module of the copy, by path, to read, the targets of
    /// a package import (`#internal`), or a package.
    fn specifier(&mut self, directory: &str, specifier: &str) {
        if specifier.starts_with('.') {
            self.module(directory, specifier);
        } else if specifier.starts_with('#') {
            self.package_import(directory);
        } else if let Some(name) = package(specifier) {
            self.imported.push((self.copy.join(directory), name));
        }
    }

    /// Reads the copy's module that `specifier`, relative to `directory`, resolves to, as Node or a TypeScript loader
    /// tries it: the file, with a source's extension, its directory's index, or the TypeScript source for a JavaScript
    /// one. Any module may be what it is when it resolves to none of those (a directory's `main`).
    fn module(&mut self, directory: &str, specifier: &str) {
        let Some(path) = joined(directory, specifier) else {
            return;
        };
        let extended = NODE_SOURCES.iter().map(|extension| format!("{path}{extension}"));
        let indexes = NODE_SOURCES.iter().map(|extension| format!("{path}/index{extension}"));
        let typescript = TYPESCRIPT_FOR
            .iter()
            .filter_map(|(javascript, typescript)| Some(format!("{}{typescript}", path.strip_suffix(javascript)?)));
        let found = std::iter::once(path.clone())
            .chain(extended)
            .chain(indexes)
            .chain(typescript)
            .find(|candidate| self.listed.contains(candidate.as_str()));
        match found {
            Some(module) => self.pending.push(module),
            None => self.any_module(),
        }
    }

    /// Notes what a package import (`#internal`) in `directory` may be: every target of the `imports` of the
    /// nearest manifest in the copy, a package or a module; any module when there is none, or a target is a pattern.
    fn package_import(&mut self, directory: &str) {
        let mut at = Some(directory);
        let manifest = std::iter::from_fn(|| {
            let here = at?;
            at = (!here.is_empty()).then(|| parent(here));
            Some(here)
        })
        .find(|here| self.listed.contains(joined(here, "package.json").unwrap_or_default().as_str()));
        let imports = manifest.and_then(|here| {
            let bytes = fs::read(self.copy.join(here).join("package.json")).ok()?;
            Some((here, serde_json::from_slice::<Value>(&bytes).ok()?["imports"].clone()))
        });
        let Some((here, imports)) = imports.filter(|(_, imports)| imports.is_object()) else {
            self.any_module();
            return;
        };
        let mut targets = Vec::new();
        strings(&imports, &mut targets);
        for target in targets {
            if target.contains('*') && target.starts_with('.') {
                self.any_module();
            } else if target.starts_with('.') {
                self.module(here, &target);
            } else if let Some(name) = package(&target) {
                self.imported.push((self.copy.join(here), name));
            }
        }
    }

    /// Reads every module of the copy: what code loads can't be told more narrowly.
    fn any_module(&mut self) {
        if !self.widened {
            self.widened = true;
            self.pending.extend(self.modules.iter().cloned());
        }
    }
}

/// Every string in `value`, an `imports` entry's targets under any conditions.
fn strings(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::String(text) => found.push(text.clone()),
        Value::Array(values) => values.iter().for_each(|value| strings(value, found)),
        Value::Object(entries) => entries.values().for_each(|value| strings(value, found)),
        _ => {}
    }
}

/// What the command evaluates or preloads through Node's options ([`INLINE_CODE`], [`PRELOADS`]), each followed by
/// its value or given it attached: only Node's own, before the script (and before `--`), or a package runner's
/// executable's.
fn node_options<'a>(command: &[&'a str]) -> Vec<NodeOption<'a>> {
    let mut programs = usize::from(command.first().is_some_and(|program| runs_executables(program)));
    let mut options = Vec::new();
    let mut arguments = command.iter().skip(1).copied();
    while let Some(argument) = arguments.next() {
        if argument == "--" {
            break;
        }
        if !argument.starts_with('-') {
            if programs == 0 {
                break;
            }
            if !RUNNER_SUBCOMMANDS.contains(&argument) {
                programs -= 1;
            }
            continue;
        }
        let (flag, attached) = option_value(argument);
        let takes = INLINE_CODE.contains(&flag) || PRELOADS.contains(&flag);
        let Some(value) = attached.or_else(|| arguments.next().filter(|_| takes)) else {
            continue;
        };
        if INLINE_CODE.contains(&flag) {
            options.push(NodeOption::Code(value));
        } else if PRELOADS.contains(&flag) {
            options.push(NodeOption::Preload(value));
        }
    }
    options
}

/// An option `argument`'s flag and the value attached to it: after `=` for a long one, after the letter for a short one
/// that takes one ([`ATTACHED`]).
fn option_value(argument: &str) -> (&str, Option<&str>) {
    if argument.starts_with("--") {
        return argument
            .split_once('=')
            .map_or((argument, None), |(flag, value)| (flag, Some(value)));
    }
    match ATTACHED.iter().find(|flag| argument.starts_with(**flag)) {
        Some(flag) if argument.len() > flag.len() && !INLINE_CODE.contains(&argument) => (flag, Some(&argument[flag.len()..])),
        _ => (argument, None),
    }
}

/// Code the command runs, or a module it loads first.
enum NodeOption<'a> {
    Code(&'a str),
    Preload(&'a str),
}

/// Where `imported`, the packages imported by name from a directory, and every package they depend on, are installed,
/// as Node finds each, followed through any link. `None` when there are more manifests than are read.
fn dependencies(imported: Vec<(PathBuf, String)>) -> Option<BTreeSet<PathBuf>> {
    let mut packages = BTreeSet::new();
    let mut pending = imported;
    while let Some((from, name)) = pending.pop() {
        let Some(package) = installed(&from, &name) else {
            continue;
        };
        if !packages.insert(package.clone()) {
            continue;
        }
        if packages.len() > MOST_READ_MANIFESTS {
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
    Some(packages)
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
/// path, a package import (`#internal`), a URL or a `node:` built-in.
fn package(specifier: &str) -> Option<String> {
    if specifier.starts_with(['.', '/', '\\', '#']) || specifier.contains(':') {
        return None;
    }
    let parts = if specifier.starts_with('@') { 2 } else { 1 };
    let name: Vec<&str> = specifier.split('/').take(parts).collect();
    (name.len() == parts).then(|| name.join("/"))
}

#[cfg(test)]
mod tests;
