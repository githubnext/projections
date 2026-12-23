//! The build needs of one application's package, for a proposal that reads one rather than every package of the
//! repository as `typescript-public-api` does: a NestJS application's, by the build need rule
//! ([`super::imports::needed`]) both share, and a script Node runs as it is ([`unbuilt_script`]), such as an MCP
//! server's entry point.

use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

use super::imports::{MOST_READ, environment_file};
use super::reader::Reader;
use super::runtime::{Mode, PROBES};
use super::tsconfig;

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

/// The directory installed packages are in, whose sources are none of the package's own.
const INSTALLED: &str = "node_modules";

/// Whether `file` is a test ([`TESTS`], [`TEST_SUFFIXES`]), which an application never loads.
pub(in crate::explore) fn test_source(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    TEST_SUFFIXES.iter().any(|suffix| name.contains(suffix)) || file.split('/').any(|segment| TESTS.contains(&segment))
}

/// A relative import that reaches no committed file: build output, or a file nobody committed.
struct Missing {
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
    let manifest = super::json_text(&project.join(&path))
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .unwrap_or(Value::Null);
    let mode = Mode::of(&manifest);
    let mut imports: Vec<(Reader, Vec<String>)> = [Mode::Require, Mode::Import].map(|mode| (Reader::Node(mode), Vec::new())).into();
    let missing = follow(project, &listed, script, mode, &mut imports);
    let mut needs = Vec::new();
    if let Some(missing) = missing {
        let sources = tracked
            .iter()
            .filter(|file| directory.is_empty() || file.starts_with(&format!("{directory}/")))
            .filter(|file| !file.split('/').any(|segment| segment == INSTALLED) && !test_source(file))
            .filter(|file| Reader::Node(mode).reads(file))
            .take(MOST_READ);
        for file in sources {
            if let Ok(text) = std::fs::read_to_string(project.join(file)) {
                add_imports(&mut imports, Reader::Node(mode.of_file(file)), &text);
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

/// The first relative import that, from `script` through the committed files its relative imports reach (in `mode`,
/// each file in its own), reaches no committed file, adding each file's bare specifiers to `imports`.
fn follow(project: &Path, listed: &BTreeSet<&str>, script: &str, mode: Mode, imports: &mut [(Reader, Vec<String>)]) -> Option<Missing> {
    let mut queue = vec![script.to_owned()];
    let mut seen: BTreeSet<String> = queue.iter().cloned().collect();
    let mut missing = None;
    let mut read = 0;
    while let Some(file) = queue.pop() {
        read += 1;
        if read > MOST_READ {
            break;
        }
        let Ok(text) = std::fs::read_to_string(project.join(&file)) else {
            continue;
        };
        let reader = Reader::Node(mode.of_file(&file));
        for specifier in reader.imports(&text) {
            if !(specifier.starts_with("./") || specifier.starts_with("../")) {
                continue;
            }
            // A query or fragment (`./x.js?raw`) is a loader's or bundler's, which Node alone doesn't resolve.
            if specifier.contains(['?', '#']) {
                continue;
            }
            let Some(path) = tsconfig::join(tsconfig::parent(&file), &specifier) else {
                continue;
            };
            let candidates = loaded(&file, &path);
            match candidates.iter().find(|candidate| listed.contains(candidate.as_str())) {
                Some(found) => {
                    if reader.reads(found) && seen.insert(found.clone()) {
                        queue.push(found.clone());
                    }
                }
                None if missing.is_none() => {
                    let local = candidates.iter().any(|candidate| project.join(candidate).is_file());
                    missing = Some(Missing {
                        importer: file.clone(),
                        path,
                        local,
                    });
                }
                None => {}
            }
        }
        add_imports(imports, reader, &text);
    }
    missing
}

/// The files Node may load for a relative import of `path` from `importer`: the path itself, then what it probes
/// ([`PROBES`]). From TypeScript, which Node runs only through a loader that resolves an import of its output
/// (`./x.js`) to its source (`x.ts`), the sources too.
fn loaded(importer: &str, path: &str) -> Vec<String> {
    let probed = std::iter::once(path.to_owned()).chain(PROBES.iter().map(|probe| format!("{path}{probe}")));
    if tsconfig::source(importer) {
        tsconfig::with_source_extensions(path).into_iter().chain(probed).collect()
    } else {
        probed.collect()
    }
}

/// Adds the bare specifiers `reader` follows in `text` (`@acme/core`, not `./x`, `/x` or `node:fs`) to its own.
fn add_imports(imports: &mut [(Reader, Vec<String>)], reader: Reader, text: &str) {
    let bare = reader
        .imports(text)
        .into_iter()
        .filter(|specifier| !specifier.starts_with(['.', '/']) && !specifier.contains(':'));
    if let Some((_, specifiers)) = imports.iter_mut().find(|(known, _)| *known == reader) {
        specifiers.extend(bare);
    }
}

/// The need of a script whose package's build output isn't committed: what imports what, and the prepare step to
/// declare.
fn missing_need(script: &str, directory: &str, missing: &Missing) -> Value {
    let Missing { importer, path, local } = missing;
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
            "import {z} from 'zod'\nimport './options'\n",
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
}
