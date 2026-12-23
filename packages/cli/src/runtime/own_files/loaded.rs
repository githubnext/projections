//! What the extractor's own code, run from a copy of the definition's own files, may load through the `node_modules`
//! lent to that copy, read from its source without running it: the packages its Node modules import by name, and
//! whether it may run an executable through a lent `.bin`. A module the extractor loads from `request.repository.root`
//! resolves its imports where it is, in the examined revision, never through the copy, so it isn't read.

use std::{collections::BTreeSet, path::Path, sync::LazyLock};

use serde_json::Value;

use crate::runtime::{constants::MOST_SCANNED_OWN_FILES, lending::Via, scope::within};

/// The extensions of the sources Node loads as modules, directly or through a TypeScript loader (`tsx`).
const NODE_SOURCES: [&str; 8] = [".js", ".mjs", ".cjs", ".jsx", ".ts", ".mts", ".cts", ".tsx"];

/// Declaration files, which name types and are never loaded.
const DECLARATIONS: [&str; 3] = [".d.ts", ".d.mts", ".d.cts"];

/// The programs that run a package's executable by name, putting `node_modules/.bin` on `PATH`.
const PACKAGE_RUNNERS: [&str; 7] = ["npx", "pnpx", "bunx", "npm", "pnpm", "yarn", "bun"];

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
    /// The packages its Node modules import by name (`@scope/name`, `name`).
    packages: BTreeSet<String>,
    /// Whether it may run an executable through a lent `.bin`: its command or its code names a package runner or
    /// `.bin`.
    executables: bool,
}

impl Loaded {
    /// Whether a lent workspace package `name`, which may load the working tree's source `how` ([`Via`]), is one this
    /// code loads. One an installed package may import always is: what installed packages import isn't read.
    pub(super) fn loads(&self, how: Via, name: &str) -> bool {
        match how {
            Via::Unheld => self.packages.contains(name),
            Via::Installed => true,
            Via::Executable => self.executables,
        }
    }
}

/// What the extractor of `definition`, its own code `code` ([`super::extractor_code`]), may load through the
/// `node_modules` lent to the copy at `copy`, which holds `files` (repository-relative). `None` when that can't be told
/// from its source: a module imports or requires one it computes (`import(name)`), a Node source can't be read, or
/// the copy holds more files than are read.
pub(super) fn read(copy: &Path, files: &[String], definition: &Value, code: &[String]) -> Option<Loaded> {
    if files.len() > MOST_SCANNED_OWN_FILES {
        return None;
    }
    let command = definition["extractor"]["command"].as_array().into_iter().flatten();
    let mut loaded = Loaded {
        executables: command.filter_map(Value::as_str).any(runs_executables),
        ..Loaded::default()
    };
    for file in files {
        let source = node_source(file);
        if !source && !within(code, file) {
            continue;
        }
        let Ok(bytes) = std::fs::read(copy.join(file)) else {
            if source {
                return None;
            }
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        loaded.executables |= RUNS_EXECUTABLES.as_ref().is_none_or(|runs| runs.is_match(&text));
        if !source {
            continue;
        }
        if crate::explore::computed_imports(&text) {
            return None;
        }
        loaded
            .packages
            .extend(crate::explore::specifiers(&text).iter().filter_map(|specifier| package(specifier)));
    }
    Some(loaded)
}

/// Whether `file` is a source Node loads as a module.
fn node_source(file: &str) -> bool {
    NODE_SOURCES.iter().any(|extension| file.ends_with(extension)) && !DECLARATIONS.iter().any(|extension| file.ends_with(extension))
}

/// Whether a command's `argument` runs a package's executable: a package runner, or a path through `.bin`.
fn runs_executables(argument: &str) -> bool {
    let program = Path::new(argument)
        .file_stem()
        .map(|stem| stem.to_string_lossy())
        .unwrap_or_default();
    PACKAGE_RUNNERS.contains(&program.as_ref()) || argument.split(['/', '\\']).any(|part| part == ".bin")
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
    use std::fs;

    /// What [`read`] makes of a copy holding `files` (path and text), its extractor run by `command`.
    fn loaded(files: &[(&str, &str)], command: Value) -> Option<Loaded> {
        let copy = tempfile::tempdir().unwrap();
        for (path, text) in files {
            fs::create_dir_all(copy.path().join(path).parent().unwrap()).unwrap();
            fs::write(copy.path().join(path), text).unwrap();
        }
        let definition = json!({"extractor": {"command": command}});
        let code = super::super::extractor_code(&definition);
        let listed: Vec<String> = files.iter().map(|(path, _)| (*path).to_owned()).collect();
        read(copy.path(), &listed, &definition, &code)
    }

    #[test]
    fn only_the_packages_its_modules_import_by_name_are_loaded() {
        let extractor = "import {readFileSync} from 'node:fs'
import path from 'path'
import {extract} from '@githubnext/projections-sdk/extractor'
import {helper} from './helper.mjs'
// import '@acme/commented'
const project = path.join(JSON.parse(readFileSync(0, 'utf8')).repository.root, 'src/index.mjs')
const loaded = await import(pathToFileURL(project).href)
";
        let found = loaded(
            &[
                (".projections/extract.mjs", extractor),
                (".projections/helper.mjs", "export * from '@acme/model/feature'\n"),
                (".projections/README.md", "Run it with `yarn projections` in the Yarn workspace.\n"),
                (".projections/types.d.ts", "import type {A} from '@acme/types'\n"),
            ],
            json!(["node", ".projections/extract.mjs"]),
        )
        .unwrap();
        assert_eq!(
            found.packages,
            ["@acme/model", "@githubnext/projections-sdk", "path"].map(str::to_owned).into()
        );
        assert!(found.loads(Via::Unheld, "@acme/model") && !found.loads(Via::Unheld, "@acme/commented"));
        assert!(!found.loads(Via::Executable, "@acme/model") && found.loads(Via::Installed, "@acme/model"));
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
        for text in ["const m = await import(name)\n", "const m = require(`./${name}`)\n"] {
            assert_eq!(loaded(&[("tools/extract.cjs", text)], json!(["node", "tools/extract.cjs"])), None);
        }
        let url = "await import(new URL('./x.mjs', import.meta.url))\nrequire('./y.cjs')\n";
        assert!(loaded(&[("tools/extract.cjs", url)], json!(["node", "tools/extract.cjs"])).is_some());
    }
}
