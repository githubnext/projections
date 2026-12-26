//! The build needs of one application's package, for a proposal that reads one rather than every package of the
//! repository as `typescript-public-api` does: a NestJS application's, by the build need rule
//! ([`super::imports::needed`]) both share, and a script Node runs as it is ([`unbuilt_script`]), such as an MCP
//! server's entry point. And, by the same rule, whether what a failed extraction couldn't find is a package's build
//! output ([`unbuilt_output`]), so its failure says it needs a build rather than an install.

use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::imports::{MOST_READ, environment_file};
use super::reader::Reader;
use super::runtime::{Mode, PROBES, Runtime};
use super::tsconfig;
use crate::explore::constants::{MAX_MANIFEST_BYTES, MOST_MANIFESTS_READ};

/// The directory installed packages are in, whose manifests aren't the repository's packages.
const INSTALLED: &str = "node_modules";

/// The build needs of the one package in `directory` of the project at `project`, read with `tsconfig`, for what it
/// `imports`: each reader with the specifiers it follows (a NestJS application's, by module system). The repository's
/// packages are found from the manifests among `files`, and `tracked` lists every committed file.
pub(in crate::explore) fn unbuilt_package(
    project: &Path,
    files: &[String],
    tracked: &[String],
    directory: &str,
    tsconfig: Option<&str>,
    imports: &[(Reader, Vec<String>)],
) -> Vec<Value> {
    let path = tsconfig::join(directory, "package.json").unwrap_or_else(|| "package.json".to_owned());
    let Some(manifest) = super::json_text(&project.join(&path)).and_then(|text| serde_json::from_str::<Value>(&text).ok()) else {
        return Vec::new();
    };
    let manifests: Vec<&String> = files
        .iter()
        .filter(|file| file.rsplit('/').next() == Some("package.json"))
        .collect();
    let workspace = super::imports::workspace_packages(project, &manifests);
    let listed: BTreeSet<&str> = tracked.iter().map(String::as_str).collect();
    let config = tsconfig
        .and_then(|path| tsconfig::Tsconfig::read(project, path))
        .unwrap_or_default();
    let mut needs: Vec<super::imports::Need> = Vec::new();
    for (reader, imported) in imports {
        for need in super::imports::needed(project, &listed, &workspace, &manifest, &config, imported, *reader) {
            if !needs.iter().any(|known| known.name() == need.name()) {
                needs.push(need);
            }
        }
    }
    super::imports::unbuilt(needs, tsconfig)
}

/// Path segments and file name endings of tests, which an application never loads.
const TESTS: [&str; 4] = ["test", "tests", "__tests__", "e2e"];
const TEST_SUFFIXES: [&str; 2] = [".spec.", ".test."];

/// The largest source or manifest read for what it imports, in bytes: discovery runs untrusted, so a file past it, a
/// link or anything but a regular file is never read ([`crate::explore::files::whole`]).
const MOST_SOURCE: u64 = 4 * 1024 * 1024;

/// `file` of `project` whole, unless it is past [`MOST_SOURCE`], a link or not a regular file.
fn read(project: &Path, file: &str) -> Option<String> {
    crate::explore::files::whole(project, file, MOST_SOURCE)
}

/// Whether `file` is a test ([`TESTS`], [`TEST_SUFFIXES`]), which an application never loads.
pub(in crate::explore) fn test_source(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    TEST_SUFFIXES.iter().any(|suffix| name.contains(suffix)) || file.split('/').any(|segment| TESTS.contains(&segment))
}

/// A relative import that reaches no committed file: build output, or a file nobody committed.
struct MissingImport {
    /// The committed file that imports it.
    importer: String,
    /// What it imports, project-relative.
    path: String,
    /// Whether the working tree has it, built there only.
    local: bool,
}

/// The build needs of the project's `script` that Node runs as it is (an MCP server's `bin`), of the project at
/// `project` whose files (relative to it) are `files`, `tracked` listing every committed file: the first relative import
/// that, from `script` through the committed files its relative imports reach, reaches no committed file (its
/// package's build output, which a build writes and `.gitignore` leaves out), and each of the repository's packages
/// what it loads needs built first ([`super::imports::needed`], as Node resolves them). Once its package's build output
/// is missing, what that output loads is unknown, so the bare imports of its package's committed sources stand for it.
/// None for its own package when a declared prepare step builds that in each revision's workspace.
pub(in crate::explore) fn unbuilt_script(project: &Path, files: &[String], tracked: &[String], script: &str) -> Vec<Value> {
    let listed: BTreeSet<&str> = tracked.iter().map(String::as_str).collect();
    let directory = package_directory(&listed, script);
    let path = tsconfig::join(&directory, "package.json").unwrap_or_else(|| "package.json".to_owned());
    let manifest = read(project, &path)
        .and_then(|text| serde_json::from_str::<Value>(projections_extractor_sdk::without_bom(&text)).ok())
        .unwrap_or(Value::Null);
    let mode = Mode::of(&manifest);
    let mut imports: Vec<(Reader, Vec<String>)> = [Mode::Require, Mode::Import].map(|mode| (Reader::Node(mode), Vec::new())).into();
    let mut modes = Modes::new(project, &listed);
    // The package's own name, through its `exports` (Node resolves a package's import of itself only with them).
    let own = manifest["name"].as_str().zip(read(project, &path)).and_then(|(name, text)| {
        let runtime = Runtime::read(projections_extractor_sdk::without_bom(&text).as_bytes(), &directory);
        matches!(runtime, Runtime::Exports(..)).then(|| (name, runtime))
    });
    let missing = follow(project, &listed, script, own.as_ref(), &mut modes, &mut imports);
    let mut needs = Vec::new();
    if let Some(missing) = missing {
        let sources = tracked
            .iter()
            .filter(|file| directory.is_empty() || file.starts_with(&format!("{directory}/")))
            .filter(|file| !file.split('/').any(|segment| segment == INSTALLED) && !test_source(file))
            .filter(|file| Reader::Node(mode).reads(file))
            .take(MOST_READ);
        for file in sources {
            if let Some(text) = read(project, file) {
                add_imports(&mut imports, modes.of(file), &text);
            }
        }
        let name = manifest["name"].as_str().unwrap_or_default();
        let built = super::prepare::steps(project)
            .iter()
            .any(|step| super::prepare::builds(step, name, &directory));
        if !built {
            needs.push(missing_need(script, &directory, &missing));
        }
    }
    let manifests: Vec<&String> = files
        .iter()
        .filter(|file| file.rsplit('/').next() == Some("package.json"))
        .collect();
    let workspace = super::imports::workspace_packages(project, &manifests);
    let config = tsconfig::Tsconfig::default();
    let mut needed: Vec<super::imports::Need> = Vec::new();
    for (reader, imported) in &imports {
        for need in super::imports::needed(project, &listed, &workspace, &manifest, &config, imported, *reader) {
            if !needed.iter().any(|known| known.name() == need.name()) {
                needed.push(need);
            }
        }
    }
    needs.extend(super::imports::unbuilt_for_node(needed));
    needs
}

/// The directory of the package `file` is in: the nearest of its directories with a committed `package.json`, else the
/// project's (`""`).
fn package_directory(listed: &BTreeSet<&str>, file: &str) -> String {
    let mut directory = tsconfig::parent(file);
    while !directory.is_empty() {
        if listed.contains(format!("{directory}/package.json").as_str()) {
            return directory.to_owned();
        }
        directory = tsconfig::parent(directory);
    }
    String::new()
}

/// The module system each file loads in: its own extension's (`.mjs`, `.cjs`), else its nearest committed
/// `package.json`'s `type`, read once per package.
struct Modes<'a> {
    project: &'a Path,
    listed: &'a BTreeSet<&'a str>,
    packages: BTreeMap<String, Mode>,
}

impl<'a> Modes<'a> {
    fn new(project: &'a Path, listed: &'a BTreeSet<&'a str>) -> Self {
        Self {
            project,
            listed,
            packages: BTreeMap::new(),
        }
    }

    /// The module system `file` loads in.
    fn of(&mut self, file: &str) -> Mode {
        let directory = package_directory(self.listed, file);
        let (project, listed) = (self.project, self.listed);
        let package = *self.packages.entry(directory.clone()).or_insert_with(|| {
            let manifest = tsconfig::join(&directory, "package.json").unwrap_or_else(|| "package.json".to_owned());
            let manifest = listed
                .contains(manifest.as_str())
                .then(|| read(project, &manifest))
                .flatten()
                .and_then(|text| serde_json::from_str::<Value>(projections_extractor_sdk::without_bom(&text)).ok())
                .unwrap_or(Value::Null);
            Mode::of(&manifest)
        });
        package.of_file(file)
    }
}

/// The first relative import (or import of its own package, `own`, by name) that, from `script` through the committed
/// files its imports reach (each in its own module system, [`Modes`]), reaches no committed file, adding each file's
/// bare specifiers to `imports`.
fn follow(
    project: &Path,
    listed: &BTreeSet<&str>,
    script: &str,
    own: Option<&(&str, Runtime)>,
    modes: &mut Modes,
    imports: &mut [(Reader, Vec<String>)],
) -> Option<MissingImport> {
    let mut queue = vec![script.to_owned()];
    let mut seen: BTreeSet<String> = queue.iter().cloned().collect();
    let mut missing = None;
    let mut count = 0;
    while let Some(file) = queue.pop() {
        count += 1;
        if count > MOST_READ {
            break;
        }
        let Some(text) = read(project, &file) else {
            continue;
        };
        let mode = modes.of(&file);
        for (specifier, loaded_as) in Reader::loads(mode, &text) {
            let candidates = if specifier.starts_with("./") || specifier.starts_with("../") {
                let Some(specifier) = module_path(&specifier, loaded_as) else {
                    continue;
                };
                let Some(path) = tsconfig::join(tsconfig::parent(&file), &specifier) else {
                    continue;
                };
                // An ES module's import names its file exactly; only CommonJS (and a TypeScript loader) probe.
                if loaded_as == Mode::Import && !tsconfig::source(&file) {
                    vec![path]
                } else {
                    loaded(project, listed, &file, &path)
                }
            } else if let Some(targets) = own.and_then(|(name, runtime)| own_targets(name, runtime, &specifier, loaded_as)) {
                targets
            } else {
                add_import(imports, specifier, loaded_as);
                continue;
            };
            match candidates.iter().find(|candidate| listed.contains(candidate.as_str())) {
                Some(found) => {
                    if Reader::Node(modes.of(found)).reads(found) && seen.insert(found.clone()) {
                        queue.push(found.clone());
                    }
                }
                None if missing.is_none() => {
                    let local = candidates.iter().any(|candidate| project.join(candidate).is_file());
                    if let Some(path) = candidates.first() {
                        missing = Some(MissingImport {
                            importer: file.clone(),
                            path: path.clone(),
                            local,
                        });
                    }
                }
                None => {}
            }
        }
    }
    missing
}

/// The files Node may load for `specifier` when it names the package `name` itself (`@acme/mcp`, `@acme/mcp/stdio`),
/// through its `exports` in `mode`; `None` for another package's.
fn own_targets(name: &str, runtime: &Runtime, specifier: &str, mode: Mode) -> Option<Vec<String>> {
    let subpath = specifier.strip_prefix(name)?;
    let subpath = if subpath.is_empty() {
        ".".to_owned()
    } else {
        format!(".{}", subpath.strip_prefix('/').map(|rest| format!("/{rest}"))?)
    };
    Some(runtime.targets(&subpath, mode))
}

/// The path a relative `specifier` names, as Node resolves it in `mode`: an ES module's import is a URL, whose query
/// and fragment (`./x.js?v=1`) name the same file and whose percent-encoded bytes are decoded (`./a%20b.js` is
/// `a b.js`); CommonJS reads them as part of the file's name, which nothing committed has, so `None`.
fn module_path(specifier: &str, mode: Mode) -> Option<String> {
    let end = specifier.find(['?', '#']);
    match (end, mode) {
        (_, Mode::Import) => decoded(&specifier[..end.unwrap_or(specifier.len())]),
        (None, Mode::Require) => Some(specifier.to_owned()),
        (Some(_), Mode::Require) => None,
    }
}

/// `path` with its `%XX` escapes decoded; `None` when an escape is malformed, decodes to a `/` or `\` (which Node
/// rejects in a file URL's path), or the bytes aren't UTF-8.
fn decoded(path: &str) -> Option<String> {
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = std::str::from_utf8(bytes.get(index + 1..index + 3)?).ok()?;
            let byte = u8::from_str_radix(hex, 16).ok()?;
            if matches!(byte, b'/' | b'\\') {
                return None;
            }
            out.push(byte);
            index += 3;
        } else {
            out.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// The files Node may load for a relative import of `path` from `importer`: the path itself, with each extension
/// Node probes, then, for a directory, the entry point its committed `package.json` names in `main` (or that
/// directory's index), then its index
/// ([`PROBES`]). From TypeScript, which Node runs only through a loader that resolves an import of its output
/// (`./x.js`) to its source (`x.ts`), the sources first.
fn loaded(project: &Path, listed: &BTreeSet<&str>, importer: &str, path: &str) -> Vec<String> {
    let (extensions, indexes): (Vec<&str>, Vec<&str>) = PROBES.iter().partition(|probe| !probe.starts_with('/'));
    let probed = |path: &str| -> Vec<String> {
        std::iter::once(path.to_owned())
            .chain(extensions.iter().map(|probe| format!("{path}{probe}")))
            .collect()
    };
    let manifest = format!("{path}/package.json");
    let main = listed
        .contains(manifest.as_str())
        .then(|| read(project, &manifest))
        .flatten()
        .and_then(|text| serde_json::from_str::<Value>(projections_extractor_sdk::without_bom(&text)).ok())
        .and_then(|manifest| tsconfig::join(path, manifest["main"].as_str()?));
    let mut found: Vec<String> = if tsconfig::source(importer) {
        tsconfig::with_source_extensions(path)
    } else {
        Vec::new()
    };
    found.extend(probed(path));
    // A `main` that names a directory loads its index.
    if let Some(main) = main {
        found.extend(probed(&main));
        found.extend(indexes.iter().map(|index| format!("{main}{index}")));
    }
    found.extend(indexes.iter().map(|index| format!("{path}{index}")));
    found
}

/// Adds what a source loads in `mode` (its own module system) of `text` to `imports`: each bare specifier
/// ([`add_import`]), with the module system it is loaded in.
fn add_imports(imports: &mut [(Reader, Vec<String>)], mode: Mode, text: &str) {
    for (specifier, loaded_as) in Reader::loads(mode, text) {
        add_import(imports, specifier, loaded_as);
    }
}

/// Adds `specifier`, loaded in `mode`, to `imports` when it is bare (`@acme/core`, not `./x`, `/x` or `node:fs`).
fn add_import(imports: &mut [(Reader, Vec<String>)], specifier: String, mode: Mode) {
    if specifier.starts_with(['.', '/']) || specifier.contains(':') {
        return;
    }
    if let Some((_, specifiers)) = imports.iter_mut().find(|(known, _)| *known == Reader::Node(mode)) {
        specifiers.push(specifier);
    }
}

/// The need of a script whose package's build output isn't committed: what imports what, and the prepare step to
/// declare.
fn missing_need(script: &str, directory: &str, missing: &MissingImport) -> Value {
    let MissingImport { importer, path, local } = missing;
    let imports = if importer == script {
        format!("its entry point {script} imports {path}")
    } else {
        format!("its entry point {script} reaches {importer}, which imports {path}")
    };
    let built = if *local { ", built only in this working tree" } else { "" };
    let package = if directory.is_empty() { "the project" } else { directory };
    json!({"kind": "build", "message": format!(
        "{imports}, which isn't committed (build output{built}): every revision a sweep or comparison reads needs {package} built first, so declare a prepare step that builds it in {}, which runs in each revision's workspace (with --trust)",
        environment_file()
    )})
}

/// What a failed extraction said it couldn't find.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Missing<'a> {
    /// A `compilerOptions.types` entry the compiler couldn't find (TS2688: `@acme/types/globals`), looked up as it
    /// looks one up ([`super::types_entries::type_packages`]).
    TypesEntry(&'a str),
    /// A module the compiler couldn't resolve (TS2307: `@acme/core`).
    Module(&'a str),
    /// A file that isn't there, project-relative (`packages/core/dist/index.js`, or one in an installed package's
    /// directory: `node_modules/@acme/core/dist/index.js`).
    File(&'a str),
}

/// A package of the repository whose build output a failed extraction couldn't find, all as its manifest says (never
/// a path the failure quoted, `.decisions/0034`): its name, its directory, and the output: an entry point, or the
/// directory its entry points are built in.
#[derive(Debug)]
pub(crate) struct UnbuiltOutput {
    name: String,
    directory: String,
    output: String,
}

impl UnbuiltOutput {
    /// What it means for the failure, in place of what installing packages would do: it needs a build, which only a
    /// prepare step makes in each revision's workspace.
    pub(crate) fn note(&self) -> String {
        let Self { name, directory, output } = self;
        let package = if directory.is_empty() { "it" } else { directory.as_str() };
        format!(
            "{output} is build output of {name}, a package of this repository, and isn't built here: no install makes it, so declare a prepare step that builds {package} in {}, which runs in each revision's workspace (with --trust).",
            super::imports::environment_file()
        )
    }
}

/// The first of `missing` that is build output of one of the repository's packages that isn't there, in the revision
/// checked out at `project` whose own files are `files` (project-relative): what the build need rule
/// ([`super::imports::needed`]) says a revision needs built. A types entry or module names a package whose files it
/// reaches, as the compiler resolves it, aren't there (named by the first); a file lies in a directory where a package's
/// build puts an entry point it declares and that the revision doesn't track (named by that directory). Manifests are read only as regular files inside the
/// checkout, never through a link, at most [`MOST_MANIFESTS_READ`] of [`MAX_MANIFEST_BYTES`] each.
pub(crate) fn unbuilt_output(project: &Path, files: &[String], missing: &[Missing<'_>]) -> Option<UnbuiltOutput> {
    let manifests: Vec<&String> = files
        .iter()
        .filter(|file| file.rsplit('/').next() == Some("package.json") && !file.split('/').any(|part| part == INSTALLED))
        .take(MOST_MANIFESTS_READ)
        .collect();
    let workspace = super::imports::read_workspace(&manifests, |manifest| {
        let text = crate::explore::files::whole(project, manifest, MAX_MANIFEST_BYTES)?;
        Some(projections_extractor_sdk::without_bom(&text).to_owned())
    });
    let listed: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let there = |file: &String| project.join(file).is_file();
    let unbuilt = |specifier: &str| {
        let (name, subpath) = super::imports::split(specifier);
        let package = workspace.get(name)?;
        let (targets, reached) = Reader::Compiler.reached(package, &subpath);
        let first = targets.first()?;
        Some((!reached.iter().any(there)).then(|| UnbuiltOutput {
            name: name.to_owned(),
            directory: package.directory.clone(),
            output: first.clone(),
        }))
    };
    missing.iter().find_map(|missing| match missing {
        // The first of the packages it names that the repository has decides.
        Missing::TypesEntry(entry) => super::types_entries::type_packages(entry)
            .iter()
            .find_map(|name| unbuilt(name))
            .flatten(),
        Missing::Module(specifier) => unbuilt(specifier).flatten(),
        Missing::File(file) => {
            let file = installed_file(&workspace, file).unwrap_or_else(|| (*file).to_owned());
            if project.join(&file).exists() {
                return None;
            }
            let (name, package) = workspace
                .iter()
                .filter(|(_, package)| package.directory.is_empty() || file.starts_with(&format!("{}/", package.directory)))
                .max_by_key(|(_, package)| package.directory.len())?;
            builds(&listed, package, &file).map(|output| UnbuiltOutput {
                name: name.clone(),
                directory: package.directory.clone(),
                output,
            })
        }
    })
}

/// The directory, when `file` (which isn't there) is in one, where `package` builds an entry point it declares, its
/// types or what Node loads (`dist`, for `./dist/index.d.ts`), never the package's own and only one the revision tracks
/// nothing in (none of `listed`).
fn builds(listed: &BTreeSet<&str>, package: &super::imports::Workspace, file: &str) -> Option<String> {
    package.entry_points().find_map(|target| {
        // A pattern's targets are a directory's files: the part before its `*` says which.
        let fixed = target.split('*').next().unwrap_or_default();
        let directory = format!("{}/", tsconfig::parent(fixed));
        let tracked = listed
            .range(directory.as_str()..)
            .next()
            .is_some_and(|tracked| tracked.starts_with(&directory));
        let output = directory != format!("{}/", package.directory) && !tracked && file.starts_with(&directory);
        output.then(|| directory.trim_end_matches('/').to_owned())
    })
}

/// `file` in an installed package's directory (`node_modules/@acme/core/dist/index.js`) as the path in the repository
/// package of that name it links to (`packages/core/dist/index.js`).
fn installed_file(workspace: &std::collections::BTreeMap<String, super::imports::Workspace>, file: &str) -> Option<String> {
    let (_, installed) = file.rsplit_once(&format!("{INSTALLED}/"))?;
    let (name, rest) = super::imports::split(installed);
    let package = workspace.get(name)?;
    tsconfig::join(&package.directory, &rest)
}

#[cfg(test)]
mod tests {
    use super::unbuilt_script;

    /// A workspace whose MCP server's `bin` imports its package's build output, whose sources import a workspace
    /// package's generated JSON and another's `dist`, none of it committed; and the committed files, as Git lists them.
    fn workspace() -> (tempfile::TempDir, Vec<String>) {
        let root = tempfile::tempdir().unwrap();
        let files = [
            ("package.json", r#"{"name": "acme", "private": true, "workspaces": ["packages/*"]}"#),
            (
                "packages/mcp/package.json",
                r#"{"name": "@acme/mcp", "type": "module", "bin": {"mcp": "bin/mcp.js"}, "dependencies": {"@modelcontextprotocol/sdk": "^1", "@acme/react": "*", "@acme/docs": "*", "zod": "^4"}}"#,
            ),
            ("packages/mcp/bin/mcp.js", "#!/usr/bin/env node\nimport '../dist/stdio.js'\n"),
            (
                "packages/mcp/src/stdio.ts",
                "import components from '@acme/react/generated/components.json' with {type: 'json'}\nimport {docs} from '@acme/docs'\nimport {z} from 'zod'\n",
            ),
            ("packages/mcp/src/stdio.test.ts", "import {render} from '@acme/testing'\n"),
            (
                "packages/react/package.json",
                r#"{"name": "@acme/react", "exports": {".": "./dist/index.js", "./generated/components.json": "./generated/components.json"}}"#,
            ),
            ("packages/docs/package.json", r#"{"name": "@acme/docs", "main": "dist/index.js"}"#),
            (
                "packages/testing/package.json",
                r#"{"name": "@acme/testing", "main": "dist/index.js"}"#,
            ),
        ];
        for (path, text) in files {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let tracked = files.map(|(path, _)| path.to_owned()).to_vec();
        (root, tracked)
    }

    fn messages(root: &tempfile::TempDir, tracked: &[String], script: &str) -> Vec<String> {
        unbuilt_script(root.path(), tracked, tracked, script)
            .iter()
            .inspect(|need| assert_eq!(need["kind"], "build"))
            .map(|need| need["message"].as_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn a_script_that_imports_build_output_needs_its_package_and_what_it_loads_built() {
        let (root, tracked) = workspace();
        let found = messages(&root, &tracked, "packages/mcp/bin/mcp.js");
        assert_eq!(found.len(), 3, "{found:#?}");
        assert_eq!(
            found[0],
            "its entry point packages/mcp/bin/mcp.js imports packages/mcp/dist/stdio.js, which isn't committed (build output): every revision a sweep or comparison reads needs packages/mcp built first, so declare a prepare step that builds it in .github/projections/environment.json, which runs in each revision's workspace (with --trust)"
        );
        assert!(found[1].starts_with("its sources import @acme/docs, a package of this repository whose entry point isn't committed (packages/docs/dist/index.js is build output)"), "{}", found[1]);
        assert!(found[2].starts_with("its sources import @acme/react, a package of this repository whose entry point isn't committed (packages/react/generated/components.json is build output)"), "{}", found[2]);
        // Node reads no tsconfig `paths`, so mapping a package to its sources isn't offered; a test's imports don't load.
        assert!(
            found
                .iter()
                .all(|message| !message.contains("compilerOptions.paths") && !message.contains("@acme/testing"))
        );

        // Built in the working tree only, it is still missing at every other revision.
        let built = root.path().join("packages/mcp/dist/stdio.js");
        std::fs::create_dir_all(built.parent().unwrap()).unwrap();
        std::fs::write(&built, "export {}\n").unwrap();
        assert!(messages(&root, &tracked, "packages/mcp/bin/mcp.js")[0].contains("(build output, built only in this working tree)"));

        // A declared prepare step that builds the server's package meets its own need, not the others'.
        let environment = root.path().join(".github/projections/environment.json");
        std::fs::create_dir_all(environment.parent().unwrap()).unwrap();
        std::fs::write(
            environment,
            r#"{"format": "projections.environment", "version": 0, "prepare": [{"id": "build", "run": ["npm", "run", "build", "--workspace=@acme/mcp"], "key": ["package-lock.json"]}]}"#,
        )
        .unwrap();
        let found = messages(&root, &tracked, "packages/mcp/bin/mcp.js");
        assert_eq!(found.len(), 2, "{found:#?}");
        assert!(found.iter().all(|message| message.starts_with("its sources import @acme/")));
    }

    #[test]
    fn node_resolves_an_es_module_s_query_and_a_directory_s_main() {
        let (root, mut tracked) = workspace();
        // An ES module's query names the same file, which isn't committed.
        std::fs::write(root.path().join("packages/mcp/bin/mcp.js"), "import '../dist/stdio.js?v=1'\n").unwrap();
        let found = messages(&root, &tracked, "packages/mcp/bin/mcp.js");
        assert!(
            found[0].starts_with("its entry point packages/mcp/bin/mcp.js imports packages/mcp/dist/stdio.js,"),
            "{found:#?}"
        );
        // A CommonJS directory import loads the entry point its committed manifest names.
        let write = |file: &str, text: &str| {
            let path = root.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("servers/notes/package.json", r#"{"name": "notes"}"#);
        write("servers/notes/server.cjs", "require('./impl')\n");
        write("servers/notes/impl/package.json", r#"{"main": "server.cjs"}"#);
        write("servers/notes/impl/server.cjs", "module.exports = {}\n");
        tracked.extend(
            [
                "servers/notes/package.json",
                "servers/notes/server.cjs",
                "servers/notes/impl/package.json",
                "servers/notes/impl/server.cjs",
            ]
            .map(str::to_owned),
        );
        assert_eq!(messages(&root, &tracked, "servers/notes/server.cjs"), Vec::<String>::new());
        // A `main` that names a directory loads that directory's index.
        write("servers/notes/impl/package.json", r#"{"main": "lib"}"#);
        write("servers/notes/impl/lib/index.js", "module.exports = {}\n");
        tracked.push("servers/notes/impl/lib/index.js".to_owned());
        assert_eq!(messages(&root, &tracked, "servers/notes/server.cjs"), Vec::<String>::new());
        // CommonJS's `import()` loads an ES module: its query names the same file, and a package resolves with `import`.
        write(
            "servers/notes/package.json",
            r#"{"name": "notes", "dependencies": {"@acme/dual": "*"}}"#,
        );
        write("servers/notes/server.cjs", "import('./bridge.mjs?v=1')\nimport('@acme/dual')\n");
        write(
            "packages/dual/package.json",
            r#"{"name": "@acme/dual", "exports": {"require": "./index.cjs", "import": "./dist/index.mjs"}}"#,
        );
        write("packages/dual/index.cjs", "module.exports = {}\n");
        tracked.extend(["packages/dual/package.json", "packages/dual/index.cjs"].map(str::to_owned));
        let found = messages(&root, &tracked, "servers/notes/server.cjs");
        assert!(
            found[0].starts_with("its entry point servers/notes/server.cjs imports servers/notes/bridge.mjs,"),
            "{found:#?}"
        );
        assert!(found[1].starts_with("its sources import @acme/dual, a package of this repository whose entry point isn't committed (packages/dual/dist/index.mjs"), "{found:#?}");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_or_device_is_never_read() {
        let (root, mut tracked) = workspace();
        // Nor is a workspace package's manifest that is one.
        std::fs::create_dir_all(root.path().join("packages/zero")).unwrap();
        std::os::unix::fs::symlink("/dev/zero", root.path().join("packages/zero/package.json")).unwrap();
        tracked.push("packages/zero/package.json".to_owned());
        // Discovery runs untrusted: a committed link to a device that never ends is refused, not read.
        std::os::unix::fs::symlink("/dev/zero", root.path().join("packages/mcp/src/zero.ts")).unwrap();
        std::os::unix::fs::symlink("/dev/zero", root.path().join("packages/mcp/bin/zero.js")).unwrap();
        tracked.extend(["packages/mcp/src/zero.ts", "packages/mcp/bin/zero.js"].map(str::to_owned));
        assert_eq!(messages(&root, &tracked, "packages/mcp/bin/mcp.js").len(), 3);
        assert_eq!(messages(&root, &tracked, "packages/mcp/bin/zero.js"), Vec::<String>::new());
    }

    #[test]
    fn a_script_whose_imports_are_committed_needs_nothing() {
        let (root, mut tracked) = workspace();
        std::fs::write(
            root.path().join("packages/mcp/bin/server.js"),
            "import {serve} from '../lib/serve.js'\n",
        )
        .unwrap();
        std::fs::create_dir_all(root.path().join("packages/mcp/lib")).unwrap();
        std::fs::write(
            root.path().join("packages/mcp/lib/serve.js"),
            "import {z} from 'zod'\nimport './options.js'\n",
        )
        .unwrap();
        std::fs::write(root.path().join("packages/mcp/lib/options.js"), "export const options = {}\n").unwrap();
        tracked.extend(
            [
                "packages/mcp/bin/server.js",
                "packages/mcp/lib/serve.js",
                "packages/mcp/lib/options.js",
            ]
            .map(str::to_owned),
        );
        assert_eq!(messages(&root, &tracked, "packages/mcp/bin/server.js"), Vec::<String>::new());
        // Reached through a committed file, the importer is named.
        std::fs::write(
            root.path().join("packages/mcp/lib/options.js"),
            "export * from '../generated/options.js'\n",
        )
        .unwrap();
        let found = messages(&root, &tracked, "packages/mcp/bin/server.js");
        assert!(
            found[0].starts_with("its entry point packages/mcp/bin/server.js reaches packages/mcp/lib/options.js, which imports packages/mcp/generated/options.js, which isn't committed"),
            "{found:#?}"
        );
    }

    /// The first need's message for `script`, once `files` are written and committed beside the workspace's.
    fn first(files: &[(&str, &str)], script: &str) -> Option<String> {
        let (root, mut tracked) = workspace();
        for (path, text) in files {
            let path_buf = root.path().join(path);
            std::fs::create_dir_all(path_buf.parent().unwrap()).unwrap();
            std::fs::write(path_buf, text).unwrap();
            if !tracked.contains(&(*path).to_owned()) {
                tracked.push((*path).to_owned());
            }
        }
        messages(&root, &tracked, script).into_iter().next()
    }

    #[test]
    fn an_es_module_s_import_names_its_file_exactly_as_a_url_does() {
        // No extension is probed: Node fails with ERR_MODULE_NOT_FOUND.
        let found = first(
            &[
                ("packages/mcp/bin/server.js", "import './options'\n"),
                ("packages/mcp/bin/options.js", "export {}\n"),
            ],
            "packages/mcp/bin/server.js",
        )
        .unwrap();
        assert!(
            found.starts_with("its entry point packages/mcp/bin/server.js imports packages/mcp/bin/options,"),
            "{found}"
        );
        // Percent-encoded bytes are the file's name.
        let found = first(
            &[
                ("packages/mcp/bin/server.js", "import './a%20b.js'\n"),
                ("packages/mcp/bin/a b.js", "export {}\n"),
            ],
            "packages/mcp/bin/server.js",
        );
        assert!(!found.as_deref().is_some_and(|found| found.contains("a%20b")), "{found:?}");
    }

    #[test]
    fn each_reached_file_loads_in_its_own_package_s_module_system() {
        // A CommonJS entry imports an ES module of a package of its own, whose static import, query and all, loads.
        let found = first(
            &[
                ("packages/mcp/cjs/package.json", r#"{"type": "commonjs"}"#),
                ("packages/mcp/cjs/entry.js", "import('../esm/bridge.js')\n"),
                ("packages/mcp/esm/package.json", r#"{"type": "module"}"#),
                ("packages/mcp/esm/bridge.js", "import './dist/stdio.js?v=1'\n"),
            ],
            "packages/mcp/cjs/entry.js",
        )
        .unwrap();
        assert!(
            found.contains("reaches packages/mcp/esm/bridge.js, which imports packages/mcp/esm/dist/stdio.js,"),
            "{found}"
        );
    }

    #[test]
    fn an_import_of_its_own_package_by_name_resolves_through_its_exports() {
        let manifest =
            r#"{"name": "@acme/mcp", "type": "module", "exports": {"./stdio": "./dist/stdio.js"}, "dependencies": {"zod": "^4"}}"#;
        let found = first(
            &[
                ("packages/mcp/package.json", manifest),
                ("packages/mcp/bin/self.js", "import '@acme/mcp/stdio'\n"),
            ],
            "packages/mcp/bin/self.js",
        )
        .unwrap();
        assert!(
            found.starts_with("its entry point packages/mcp/bin/self.js imports packages/mcp/dist/stdio.js,"),
            "{found}"
        );
    }
}
