//! What a `typescript-public-api` proposal's packages import, and whether it is there to read: the repository's own
//! packages whose types aren't committed, so every revision needs them built, and entry points that export nothing.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

use super::entries::{self, Export};
use super::tsconfig;

/// A package of the repository: its directory, its public subpaths (patterns too), whether its manifest has an
/// `exports` map, and the files `types`, `typings` and `main` name, project-relative.
pub(super) struct Workspace {
    directory: String,
    exports: Vec<Export>,
    mapped: bool,
    legacy: Vec<String>,
}

impl Workspace {
    /// The files an import of `subpath` (`.`, `./feature`) of this package reaches, as the compiler resolves it:
    /// through its `exports` map when it has one (a pattern's `*` filled in), else `types`, `typings` and `main` for
    /// the package itself and the path under its directory for a deeper one. Empty when that can't be told.
    fn targets(&self, subpath: &str) -> Vec<String> {
        if !self.mapped && subpath != "." {
            let Some(path) = tsconfig::join(&self.directory, subpath) else {
                return Vec::new();
            };
            return ["", ".ts", ".tsx", ".d.ts", "/index.ts", "/index.d.ts"]
                .iter()
                .map(|suffix| format!("{path}{suffix}"))
                .collect();
        }
        let exact: Vec<String> = self
            .exports
            .iter()
            .filter(|export| export.subpath == subpath && !export.wildcard())
            .flat_map(|export| export.targets.clone())
            .collect();
        if !exact.is_empty() || (!self.mapped && subpath == ".") {
            return exact.into_iter().chain(self.legacy.iter().cloned()).collect();
        }
        self.exports
            .iter()
            .filter_map(|export| {
                let (before, after) = export.subpath.split_once('*')?;
                let star = subpath.strip_prefix(before)?.strip_suffix(after)?;
                Some(export.targets.iter().map(move |target| target.replace('*', star)))
            })
            .flatten()
            .collect()
    }
}

/// Directories of samples, examples and test fixtures: the packages in them are demonstrations, often named after the
/// package they demonstrate, and never what the repository's own packages import.
const DEMONSTRATIONS: [&str; 7] = ["sample", "samples", "example", "examples", "fixture", "fixtures", "__fixtures__"];

/// The repository's packages by name, outside samples, examples and fixtures.
pub(super) fn workspace_packages(project: &Path, manifests: &[&String]) -> BTreeMap<String, Workspace> {
    manifests
        .iter()
        .filter(|manifest| !manifest.split('/').any(|directory| DEMONSTRATIONS.contains(&directory)))
        .filter_map(|manifest| workspace(project, manifest))
        .collect()
}

/// The package whose manifest is at `manifest`, and its name.
fn workspace(project: &Path, manifest: &str) -> Option<(String, Workspace)> {
    let text = super::json_text(&project.join(manifest))?;
    let value: Value = serde_json::from_str(&text).ok()?;
    let name = value["name"].as_str()?.to_owned();
    let directory = manifest
        .strip_suffix("package.json")
        .unwrap_or_default()
        .trim_end_matches('/')
        .to_owned();
    let (exports, _) = entries::exports(text.as_bytes(), &directory);
    let legacy = ["types", "typings", "main"]
        .iter()
        .filter_map(|field| tsconfig::join(&directory, value[*field].as_str()?))
        .collect();
    let mapped = value.get("exports").is_some();
    Some((
        name,
        Workspace {
            directory,
            exports,
            mapped,
            legacy,
        },
    ))
}

/// What one of a package's sources imports: the files its relative imports reach, and its imports of the package
/// itself by name (`@acme/core/feature` in `@acme/core`) that reach no committed file, since the manifest leads them to
/// build output: they resolve only where a tsconfig's `compilerOptions.paths` maps them back to sources.
#[derive(Debug, Default)]
pub(super) struct Imports {
    pub relative: Vec<String>,
    pub unbuilt: Vec<String>,
}

/// What each TypeScript source (among `files`) of the package in `directory` imports, at most [`MOST_READ`] of them,
/// never an installed package's (under [`INSTALLED`]); `listed` are the committed files.
pub(super) fn package_imports(
    project: &Path,
    files: &[String],
    listed: &std::collections::BTreeSet<&str>,
    directory: &str,
) -> BTreeMap<String, Imports> {
    let own = tsconfig::join(directory, "package.json").and_then(|manifest| workspace(project, &manifest));
    files
        .iter()
        .filter(|file| directory.is_empty() || file.starts_with(&format!("{directory}/")))
        .filter(|file| tsconfig::source(file) && !file.split('/').any(|part| part == INSTALLED))
        .take(MOST_READ)
        .filter_map(|file| {
            let text = std::fs::read_to_string(project.join(file)).ok()?;
            let mut imports = Imports::default();
            for specifier in specifiers(&text) {
                if specifier.starts_with('.') {
                    imports
                        .relative
                        .extend(tsconfig::join(tsconfig::parent(file), &specifier).and_then(|path| {
                            tsconfig::module_files(&path)
                                .into_iter()
                                .find(|file| listed.contains(file.as_str()))
                        }));
                    continue;
                }
                let Some((name, package)) = &own else { continue };
                let (imported, subpath) = split(&specifier);
                let built = package
                    .targets(&subpath)
                    .iter()
                    .flat_map(|target| std::iter::once(target.clone()).chain(entries::discoverable(target)))
                    .any(|file| listed.contains(file.as_str()));
                if imported == name && !built {
                    imports.unbuilt.push(specifier);
                }
            }
            Some((file.clone(), imports))
        })
        .collect()
}

/// Source files read for their imports at most.
const MOST_READ: usize = 2_000;

/// The directory installed packages are in, whose sources are none of the package's own.
const INSTALLED: &str = "node_modules";

/// A module specifier a file imports, exports from or requires.
static SPECIFIERS: std::sync::LazyLock<Option<regex::Regex>> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r#"(?m)(?:\bfrom\s*|\bimport\s*\(\s*|\brequire\s*\(\s*|^\s*import\s*)['"]([^'"\n]+)['"]"#).ok()
});

/// The module specifiers `text` imports, exports from or requires, its comments and other strings aside: found in its
/// code alone ([`masked`]), and read from the strings where they stand.
pub(super) fn specifiers(text: &str) -> Vec<String> {
    let Some(specifiers) = SPECIFIERS.as_ref() else {
        return Vec::new();
    };
    let code = masked(text);
    specifiers
        .captures_iter(&code)
        .filter_map(|found| found.get(1))
        .map(|found| text[found.range()].to_owned())
        .filter(|specifier| !specifier.trim().is_empty())
        .collect()
}

/// `text` with its comments and the contents of its strings and template literals blanked, newlines kept, at the same
/// byte offsets: an import written inside a string (`"import('./x')"`) isn't code. Regular expression literals are
/// read as code.
fn masked(text: &str) -> String {
    enum State {
        Code,
        Line,
        Block,
        Quoted(char),
    }
    fn blank(masked: &mut String, character: char) {
        if character == '\n' {
            masked.push('\n');
        } else {
            masked.extend(std::iter::repeat_n(' ', character.len_utf8()));
        }
    }
    let mut masked = String::with_capacity(text.len());
    let mut state = State::Code;
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match state {
            State::Code => match (character, characters.peek()) {
                ('/', Some('/')) => {
                    state = State::Line;
                    blank(&mut masked, character);
                }
                ('/', Some('*')) => {
                    state = State::Block;
                    blank(&mut masked, character);
                    blank(&mut masked, characters.next().unwrap_or('*'));
                }
                ('\'' | '"' | '`', _) => {
                    state = State::Quoted(character);
                    masked.push(character);
                }
                _ => masked.push(character),
            },
            State::Line => {
                if character == '\n' {
                    state = State::Code;
                }
                blank(&mut masked, character);
            }
            State::Block => {
                blank(&mut masked, character);
                if character == '*' && characters.peek() == Some(&'/') {
                    blank(&mut masked, characters.next().unwrap_or('/'));
                    state = State::Code;
                }
            }
            State::Quoted(quote) => {
                if character == '\\' {
                    blank(&mut masked, character);
                    if let Some(escaped) = characters.next() {
                        blank(&mut masked, escaped);
                    }
                } else if character == quote {
                    masked.push(character);
                    state = State::Code;
                } else {
                    blank(&mut masked, character);
                }
            }
        }
    }
    masked
}

/// A bare specifier's package name and subpath: `@acme/core/feature` is `@acme/core` and `./feature`.
fn split(specifier: &str) -> (&str, String) {
    let segments = if specifier.starts_with('@') { 2 } else { 1 };
    let end = specifier
        .match_indices('/')
        .nth(segments - 1)
        .map_or(specifier.len(), |(index, _)| index);
    let rest = &specifier[end..];
    (&specifier[..end], if rest.is_empty() { ".".to_owned() } else { format!(".{rest}") })
}

/// Whether a `compilerOptions.paths` pattern (`@acme/core`, `@acme/*`) matches `specifier`.
fn matches(pattern: &str, specifier: &str) -> bool {
    match pattern.split_once('*') {
        Some((before, after)) => {
            specifier.len() >= before.len() + after.len() && specifier.starts_with(before) && specifier.ends_with(after)
        }
        None => pattern == specifier,
    }
}

/// What the package in `directory` (its manifest `manifest`), read with `tsconfig`, needs built first: each package of
/// the repository (`workspace`) it depends on whose types, for a specifier its sources (among `files`) import, aren't
/// there to read at every revision because none of the files that import reaches is `tracked` (build output that
/// isn't committed, though it may be built in the working tree). An import that `compilerOptions.paths` maps, or of a
/// package whose project the tsconfig references (which the extractor reads from its sources), needs nothing.
pub(super) fn unbuilt(
    project: &Path,
    files: &[String],
    tracked: &[String],
    workspace: &BTreeMap<String, Workspace>,
    directory: &str,
    manifest: &Value,
    tsconfig: Option<&str>,
) -> Vec<Value> {
    let listed: std::collections::BTreeSet<&str> = tracked.iter().map(String::as_str).collect();
    let config = tsconfig
        .and_then(|path| tsconfig::Tsconfig::read(project, path))
        .unwrap_or_default();
    let referenced = |package: &Workspace| {
        config
            .references
            .iter()
            .any(|reference| package.directory.is_empty() || reference.starts_with(&format!("{}/", package.directory)))
    };
    let dependencies: BTreeMap<&str, &Workspace> = ["dependencies", "devDependencies", "peerDependencies", "optionalDependencies"]
        .iter()
        .filter_map(|field| manifest[*field].as_object())
        .flat_map(|dependencies| dependencies.keys())
        .filter(|name| manifest["name"].as_str() != Some(name.as_str()))
        .filter_map(|name| Some((name.as_str(), workspace.get(name)?)))
        .filter(|(_, package)| !referenced(package))
        .collect();
    if dependencies.is_empty() {
        return Vec::new();
    }
    // Each import's first target, and whether the working tree has it built.
    let mut needed: BTreeMap<&str, (String, bool)> = BTreeMap::new();
    for text in files
        .iter()
        .filter(|file| directory.is_empty() || file.starts_with(&format!("{directory}/")))
        .filter(|file| tsconfig::source(file))
        .take(MOST_READ)
        .filter_map(|file| std::fs::read_to_string(project.join(file)).ok())
    {
        for specifier in specifiers(&text) {
            let (name, subpath) = split(&specifier);
            let Some((name, package)) = dependencies.get_key_value(name) else {
                continue;
            };
            if needed.contains_key(name) || config.paths.iter().any(|pattern| matches(pattern, &specifier)) {
                continue;
            }
            let targets = package.targets(&subpath);
            let reached: Vec<String> = targets
                .iter()
                .flat_map(|target| std::iter::once(target.clone()).chain(entries::discoverable(target)))
                .collect();
            // Built in the working tree only, it is still missing at every other revision a sweep or comparison reads.
            if let Some(first) = targets
                .first()
                .filter(|_| !reached.iter().any(|file| listed.contains(file.as_str())))
            {
                let local = reached.iter().any(|file| project.join(file).is_file());
                needed.insert(name, (first.clone(), local));
            }
        }
    }
    let steps = super::prepare::steps(project);
    needed
        .into_iter()
        // A declared prepare step that builds the package builds it in each revision's workspace.
        .filter(|(name, _)| !steps.iter().any(|step| super::prepare::builds(step, name, &dependencies[name].directory)))
        .map(|(name, (target, local))| {
            let package = dependencies[name];
            let built = if local { ", built only in this working tree" } else { "" };
            json!({"kind": "build", "message": format!(
                "its sources import {name}, a package of this repository whose types aren't committed ({target} is build output{built}): every revision a sweep or comparison reads needs {} built first, so declare a prepare step that builds it in {}, which runs in each revision's workspace (with --trust), or map {name} to its sources with compilerOptions.paths in {}",
                if package.directory.is_empty() { "it" } else { package.directory.as_str() },
                environment_file(),
                tsconfig.unwrap_or("its tsconfig"))})
        })
        .collect()
}

/// The project's environment file, where prepare steps are declared.
pub(super) fn environment_file() -> String {
    format!("{}/{}", crate::project::directories()[0], crate::environment::FILE)
}

/// A line comment or block comment.
static COMMENTS: std::sync::LazyLock<Option<regex::Regex>> = std::sync::LazyLock::new(|| regex::Regex::new(r"(?s)/\*.*?\*/|//[^\n]*").ok());
/// `export {}`, which only makes a file a module.
static EMPTY_EXPORT: std::sync::LazyLock<Option<regex::Regex>> =
    std::sync::LazyLock::new(|| regex::Regex::new(r"export\s*\{\s*\}\s*;?").ok());

/// Whether the source `file` exports nothing but says it is a module: `export {}` and comments alone.
pub(super) fn placeholder_module(project: &Path, file: &str) -> bool {
    let (Some(comments), Some(empty)) = (COMMENTS.as_ref(), EMPTY_EXPORT.as_ref()) else {
        return false;
    };
    let Ok(text) = std::fs::read_to_string(project.join(file)) else {
        return false;
    };
    let code = comments.replace_all(&text, "");
    empty.is_match(&code) && empty.replace_all(&code, "").trim().is_empty()
}

#[cfg(test)]
mod tests {
    #[test]
    fn specifiers_are_read_from_code_not_strings_or_comments() {
        let text = concat!(
            "import { a } from './a';\n",
            "export * from \"./b\";\n",
            "// import './commented';\n",
            "/* export * from './blocked'; */\n",
            "export const example = \"import('./optional')\";\n",
            "const template = `require('./templated')`;\n",
            "const escaped = 'it\\'s from \"./quoted\"';\n",
            "const lazy = () => import('./lazy');\n",
            "const ünïcode = require('./ünïcode');\n",
        );
        assert_eq!(super::specifiers(text), ["./a", "./b", "./lazy", "./ünïcode"]);
    }
}
