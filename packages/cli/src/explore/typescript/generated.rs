//! Code a package's public API imports that Git doesn't list: generated code (a Prisma client, GraphQL types) that a
//! build step writes and `.gitignore` leaves out, so no revision a sweep or comparison reads has it, however long the
//! working tree has had it.

use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;

use super::imports::{environment_file, specifiers};
use super::tsconfig;

/// Source files followed from the entry points at most.
const MOST_READ: usize = 2_000;

/// Extensions of the code a relative import may name, which the compiler resolves.
const CODE: [&str; 8] = [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"];

/// Extensions of what else a relative import may name (styles, data, images, documents), which the extractor doesn't
/// read.
const OTHER: [&str; 22] = [
    "css", "scss", "sass", "less", "json", "svg", "png", "jpg", "jpeg", "gif", "webp", "avif", "ico", "html", "md", "mdx", "txt", "yaml",
    "yml", "graphql", "gql", "wasm",
];

/// What the package in `directory` (its manifest `manifest`) needs generated first: the first relative import its
/// entry points (`entries`, source files) reach, through the relative imports of the files they import, that reaches no
/// file Git lists (`tracked`). Its message names the script that generates it when the package's or the project's
/// manifest has one (`generate`, `codegen`, `prisma generate`).
pub(super) fn ungenerated(project: &Path, tracked: &[String], directory: &str, manifest: &Value, entries: &[String]) -> Option<Value> {
    let listed: BTreeSet<&str> = tracked.iter().map(String::as_str).collect();
    let mut queue: Vec<String> = entries.iter().filter(|file| listed.contains(file.as_str())).cloned().collect();
    let mut seen: BTreeSet<String> = queue.iter().cloned().collect();
    let mut read = 0;
    while let Some(file) = queue.pop() {
        read += 1;
        if read > MOST_READ {
            break;
        }
        let Ok(text) = std::fs::read_to_string(project.join(&file)) else {
            continue;
        };
        let parent = file.rsplit_once('/').map_or("", |(parent, _)| parent);
        for specifier in specifiers(&text)
            .iter()
            .filter(|specifier| specifier.starts_with("./") || specifier.starts_with("../"))
        {
            // An import with a bundler's query (Vite's `./embed.css?inline`, `./shape.ts?raw`) is an asset the bundler
            // turns into a value, typed by its declarations for the query, never a module the compiler follows.
            if specifier.contains(['?', '#']) {
                continue;
            }
            let Some(path) = tsconfig::join(parent, specifier) else {
                continue;
            };
            let Some(candidates) = candidates(&path) else {
                continue;
            };
            match candidates.iter().find(|candidate| listed.contains(candidate.as_str())) {
                Some(found) => {
                    if seen.insert(found.clone()) {
                        queue.push(found.clone());
                    }
                }
                None => {
                    let local = candidates.iter().any(|candidate| project.join(candidate).is_file());
                    return Some(need(project, directory, manifest, &path, &file, local));
                }
            }
        }
    }
    None
}

/// The files a relative import of `path` may resolve to, as the compiler resolves it; none for one of something
/// other than code (styles, data, images), which the extractor doesn't read.
fn candidates(path: &str) -> Option<Vec<String>> {
    let name = path.rsplit('/').next().unwrap_or(path);
    if let Some(extension) = CODE.iter().find(|extension| name.ends_with(*extension)) {
        // A module names its source by its output (`./types.js` for `types.ts`): the compiler reads the source, then a
        // declaration, before the output itself.
        let stem = &path[..path.len() - extension.len()];
        let declaration = match *extension {
            ".mjs" | ".mts" => ".d.mts",
            ".cjs" | ".cts" => ".d.cts",
            _ => ".d.ts",
        };
        return Some(
            tsconfig::with_source_extensions(path)
                .into_iter()
                .chain([format!("{stem}{declaration}"), path.to_owned()])
                .collect(),
        );
    }
    if name
        .rsplit_once('.')
        .is_some_and(|(_, extension)| OTHER.contains(&extension.to_ascii_lowercase().as_str()))
    {
        return None;
    }
    Some(
        [
            "",
            ".ts",
            ".tsx",
            ".d.ts",
            ".mts",
            ".cts",
            ".js",
            ".jsx",
            ".mjs",
            ".cjs",
            "/index.ts",
            "/index.tsx",
            "/index.d.ts",
            "/index.js",
            "/index.jsx",
        ]
        .iter()
        .map(|suffix| format!("{path}{suffix}"))
        .collect(),
    )
}

/// Commands that run a task in every workspace of a monorepo, so a root script of them reaches each package unless
/// it selects some ([`SELECTORS`]).
const ACROSS_WORKSPACES: [&str; 7] = [
    "turbo ",
    "nx ",
    "lerna ",
    "workspaces foreach",
    "pnpm -r",
    "--recursive",
    "--workspaces",
];

/// What makes a task runner run in some workspaces only: then the script reaches a package only by naming it.
const SELECTORS: [&str; 8] = [
    "--filter",
    " -F ",
    "--scope",
    "--projects",
    "--include",
    "--exclude",
    "--ignore",
    "nx run ",
];

/// The files `command` sends its standard output to with `>` or `>>` (not `2>`, nor a duplication like `>&2`), each
/// unquoted and with the directory a preceding `cd` moved to: relative to where the script runs.
fn redirects(command: &str) -> Vec<String> {
    let mut targets = Vec::new();
    let mut moved = String::new();
    let mut rest = command;
    loop {
        // A `cd DIR` before the next redirect moves the script.
        let next = rest.find('>');
        if let Some(cd) = rest
            .find("cd ")
            .filter(|cd| next.is_none_or(|next| *cd < next) && (*cd == 0 || rest[..*cd].ends_with([' ', '&', ';', '(', '|'])))
        {
            let (directory, after) = word(&rest[cd + 3..]);
            moved = join(&moved, &directory);
            rest = after;
            continue;
        }
        let Some(index) = next else {
            break;
        };
        let before = rest[..index].chars().last();
        let mut after = &rest[index + 1..];
        after = after.strip_prefix('>').unwrap_or(after);
        let (target, remainder) = word(after);
        let stderr = before.is_some_and(|character| character.is_ascii_digit() && character != '1');
        if !stderr && !target.is_empty() && !target.starts_with('&') {
            targets.push(join(&moved, &target));
        }
        rest = remainder;
    }
    targets
}

/// The next shell word of `text`, unquoted (`'a b'`, `"a b"`), and what follows it.
fn word(text: &str) -> (String, &str) {
    let text = text.trim_start();
    let mut word = String::new();
    let mut quote: Option<char> = None;
    for (index, character) in text.char_indices() {
        match (quote, character) {
            (Some(open), close) if close == open => quote = None,
            (Some(_), other) => word.push(other),
            (None, '\'' | '"') => quote = Some(character),
            (None, other) if other.is_whitespace() || matches!(other, ';' | '&' | '|' | ')') => return (word, &text[index..]),
            (None, other) => word.push(other),
        }
    }
    (word, "")
}

/// `path` from `base`, both relative with `/`, `.` and `..` resolved by name.
fn join(base: &str, path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in base.split('/').chain(path.split('/')) {
        match part {
            "" | "." => (),
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// Flags that name the file a command writes (`tailwindcss --output ./src/out.css`, `esbuild --outfile=dist/a.js`).
const OUTPUT_FILES: [&str; 5] = ["--output", "--out-file", "--outfile", "--out", "-o"];
/// Flags that name the directory a command writes into.
const OUTPUT_DIRECTORIES: [&str; 3] = ["--out-dir", "--outdir", "--outDir"];

/// The files and directories `command` names with an output flag ([`OUTPUT_FILES`], [`OUTPUT_DIRECTORIES`]): each
/// unquoted, as `--flag value` or `--flag=value`.
fn outputs(command: &str) -> (Vec<String>, Vec<String>) {
    let (mut files, mut directories) = (Vec::new(), Vec::new());
    // A `cd DIR` moves what follows, as with redirects.
    let mut moved = String::new();
    let mut rest = command;
    while !rest.trim().is_empty() {
        // An opening shell group (`(cd packages/x && …)`) is no part of the word after it.
        let (token, after) = word(rest.trim_start().trim_start_matches('('));
        rest = after.trim_start_matches([';', '&', '|', ')']);
        if token == "cd" {
            let (directory, after) = word(rest);
            moved = join(&moved, &directory);
            rest = after.trim_start_matches([';', '&', '|', ')']);
            continue;
        }
        let (flag, value) = match token.split_once('=') {
            Some((flag, value)) => (flag.to_owned(), Some(value.to_owned())),
            None => (token.clone(), None),
        };
        let (is_file, is_directory) = (OUTPUT_FILES.contains(&flag.as_str()), OUTPUT_DIRECTORIES.contains(&flag.as_str()));
        if !is_file && !is_directory {
            continue;
        }
        let value = match value {
            Some(value) => value,
            None => {
                let (value, after) = word(rest);
                rest = after;
                value
            }
        };
        if !value.is_empty() {
            let value = join(&moved, &value);
            if is_file { files.push(value) } else { directories.push(value) }
        }
    }
    (files, directories)
}

/// Whether `command`, run in `directory` (project-relative), may write `path` (an import, resolved as the compiler
/// resolves it): unless it sends its output to some other file, by a redirect or an output flag.
fn writes_only(command: &str, directory: &str, path: &str) -> bool {
    let mut resolved = candidates(path).unwrap_or_default();
    resolved.push(path.to_owned());
    let writes = |target: &String| {
        let written = join(directory, target);
        resolved.contains(&written)
    };
    // A directory it writes into holds the import when it holds any file the import may resolve to (the root holds all).
    let holds = |target: &String| {
        let written = join(directory, target);
        written.is_empty() || resolved.iter().any(|file| file.starts_with(&format!("{written}/")))
    };
    let (named, into) = outputs(command);
    // An output flag may name a file or a directory (`-o src/api` for a generator writing several files).
    redirects(command).iter().all(writes) && named.iter().all(|target| writes(target) || holds(target)) && into.iter().all(holds)
}

/// Whether `command` names `needle` (a package's name or directory) as one to run in: not only after `!` or as what
/// `--ignore` or `--exclude` leaves out.
fn names(command: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    command.match_indices(needle).any(|(index, _)| {
        let before = command[..index].trim_end_matches(['\'', '"']);
        let excluded = before.ends_with('!')
            || ["--ignore", "--exclude"].iter().any(|flag| {
                let flag_before = before.trim_end_matches('=').trim_end();
                flag_before.ends_with(flag)
            });
        // Only the name itself: `@acme/db` isn't `@acme/dbx`.
        let after = command[index + needle.len()..].chars().next();
        !excluded && after.is_none_or(|character| !(character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '/' | '.')))
    })
}

/// The need of a package whose `file` imports `path`, which Git doesn't list; `local` when the working tree has it.
fn need(project: &Path, directory: &str, manifest: &Value, path: &str, file: &str, local: bool) -> Value {
    let root: Option<Value> = std::fs::read_to_string(project.join("package.json"))
        .ok()
        .and_then(|text| serde_json::from_str(projections_extractor_sdk::without_bom(&text)).ok());
    let generates = |name: &str, command: &str, own: bool| {
        let words = |text: &str| text.contains("generate") || text.contains("codegen");
        // A package's script runs in its folder, the root's at the root.
        (words(name) || words(command)) && writes_only(command, if own { directory } else { "" }, path)
    };
    // The package's own scripts, then the root's that plausibly reach the package: by naming it, or by running a task
    // in every workspace. A root script about something else (writing an example .env from a secrets manager) isn't
    // the package's step.
    let package_name = manifest["name"].as_str().unwrap_or_default();
    let reaches = |command: &str| {
        names(command, directory)
            || names(command, package_name)
            || (ACROSS_WORKSPACES.iter().any(|runner| command.contains(runner))
                && !SELECTORS.iter().any(|selector| command.contains(selector)))
    };
    let scripts = |manifest: Option<&Value>, own: bool| -> Vec<(String, String, bool)> {
        manifest
            .and_then(|manifest| manifest["scripts"].as_object())
            .into_iter()
            .flat_map(|scripts| scripts.iter())
            .filter_map(|(name, command)| command.as_str().map(|command| (name.clone(), command.to_owned(), own)))
            .collect()
    };
    let script = scripts(Some(manifest), true)
        .into_iter()
        .chain(scripts(root.as_ref().filter(|_| !directory.is_empty()), false))
        .find(|(name, command, own)| generates(name, command, *own) && (*own || reaches(command)))
        .map(|(name, command, _)| (name, command));
    let step = match script {
        Some((name, command)) => format!(" (its {name} script, `{command}`)"),
        None => String::new(),
    };
    let generated = if local {
        ", generated only in this working tree"
    } else {
        ", not generated yet"
    };
    let package = if directory.is_empty() { "the package" } else { directory };
    json!({"kind": "build", "message": format!(
        "its public API imports {path} (from {file}), which Git doesn't list{generated}: no revision a sweep or comparison reads has it, so {package} gets its own proposal, and needs a prepare step that generates it{step} in {}, which runs in each revision's workspace (with --trust)",
        environment_file())})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relative_import_resolves_to_code_files_only() {
        assert_eq!(candidates("src/styles.css"), None);
        assert_eq!(candidates("src/data.json"), None);
        let types = candidates("generated/types").unwrap();
        assert!(types.contains(&"generated/types.ts".to_owned()) && types.contains(&"generated/types/index.d.ts".to_owned()));
        // The source first, then its declaration, then the output.
        let module = candidates("generated/types.js").unwrap();
        assert_eq!(module.first().map(String::as_str), Some("generated/types.ts"));
        assert_eq!(&module[module.len() - 2..], ["generated/types.d.ts", "generated/types.js"]);
        let module = candidates("client.mjs").unwrap();
        assert_eq!(module.first().map(String::as_str), Some("client.mts"));
        assert!(module.contains(&"client.d.mts".to_owned()));
        assert!(candidates("src/component").unwrap().contains(&"src/component/index.jsx".to_owned()));
        // A dotted name that isn't an extension is still a module.
        assert!(candidates("src/v1.2-client").unwrap().contains(&"src/v1.2-client.ts".to_owned()));
        assert!(candidates("src/user.model").unwrap().contains(&"src/user.model.ts".to_owned()));
    }

    #[test]
    fn only_a_script_that_may_write_the_code_is_its_step() {
        let project = tempfile::tempdir().unwrap();
        std::fs::write(
            project.path().join("package.json"),
            r#"{"workspaces": ["packages/*"], "scripts": {"i-gen-env": "infisical secrets generate-example-env --tags=app > .env.app.example"}}"#,
        )
        .unwrap();
        let message = |manifest: Value| {
            need(
                project.path(),
                "packages/db",
                &manifest,
                "packages/db/generated/types",
                "packages/db/index.ts",
                true,
            )["message"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        // A root script writing some other file is no step of the package's.
        let unrelated = message(json!({"name": "@acme/db"}));
        assert!(unrelated.contains("needs a prepare step that generates it in "), "{unrelated}");
        // The package's own is, and so is the root's that names the package or runs in every workspace.
        assert!(message(json!({"scripts": {"generate": "prisma generate"}})).contains("(its generate script, `prisma generate`)"));
        std::fs::write(
            project.path().join("package.json"),
            r#"{"scripts": {"codegen": "turbo run codegen", "env:generate": "node env.js > .env"}}"#,
        )
        .unwrap();
        assert!(message(json!({"name": "@acme/db"})).contains("(its codegen script, `turbo run codegen`)"));
        let x = "packages/x";
        assert!(writes_only(
            "graphql-codegen > src/generated/types.ts",
            x,
            "packages/x/src/generated/types.ts"
        ));
        assert!(writes_only("tsc 2>&1", x, "a/b"));
        // An extensionless import, resolved as the compiler does; a quoted target; one in a folder `cd` moved to.
        assert!(writes_only("graphql-codegen > generated/types.ts", x, "packages/x/generated/types"));
        assert!(writes_only(
            "graphql-codegen > 'generated/my types.ts'",
            x,
            "packages/x/generated/my types"
        ));
        assert!(writes_only(
            "cd packages/x && graphql-codegen > \"generated/types.ts\"",
            "",
            "packages/x/generated/types"
        ));
        assert!(writes_only("tsc 2> errors.log", x, "a/b"));
        // Duplicating standard error doesn't hide where the output goes, nor does a name the import's ends with.
        assert!(!writes_only(
            "node generate-env.js > .env.example 2>&1",
            x,
            "packages/x/generated/types"
        ));
        assert!(!writes_only(
            "node generate-env.js >> .env.example",
            x,
            "packages/x/generated/types"
        ));
        assert!(!writes_only("node generate.js > types.ts", x, "packages/x/generated/types"));
        // An output flag names what a command writes, as a redirect does: a stylesheet build writes its own file.
        assert!(!writes_only(
            "tailwindcss --input ./src/styles.css --output ./src/tailwind.generated.css",
            x,
            "packages/x/src/generated/types"
        ));
        assert!(writes_only(
            "codegen --out-file=src/generated/types.ts",
            x,
            "packages/x/src/generated/types"
        ));
        assert!(writes_only(
            "codegen -o src/generated/types.ts",
            x,
            "packages/x/src/generated/types"
        ));
        assert!(writes_only("codegen --out-dir src/generated", x, "packages/x/src/generated/types"));
        assert!(!writes_only("codegen --outDir dist", x, "packages/x/src/generated/types"));
        // `-o` naming a generator's output directory; a `cd` inside a shell group.
        assert!(writes_only(
            "openapi-generator-cli generate -i api.yaml -o src/generated",
            x,
            "packages/x/src/generated/api"
        ));
        assert!(writes_only(
            "(cd packages/x && graphql-codegen --output generated/types.ts)",
            "",
            "packages/x/generated/types"
        ));
        // A directory holding the import's `index.ts`, the root, and an output a `cd` moved.
        assert!(writes_only(
            "codegen --out-dir src/generated/types",
            x,
            "packages/x/src/generated/types"
        ));
        assert!(writes_only("codegen --out-dir .", "", "packages/x/src/generated/types"));
        assert!(writes_only(
            "cd packages/x && graphql-codegen --output generated/types.ts",
            "",
            "packages/x/generated/types"
        ));
        // Excluding the package isn't naming it.
        assert!(names("turbo run codegen --filter=@acme/db", "@acme/db"));
        assert!(!names("turbo run codegen --filter='!@acme/db'", "@acme/db"));
        assert!(!names("lerna run codegen --ignore @acme/db", "@acme/db"));
        assert!(!names("turbo run codegen --filter=@acme/dbx", "@acme/db"));
        // A task runner limited to other workspaces doesn't reach this one.
        std::fs::write(
            project.path().join("package.json"),
            r#"{"scripts": {"codegen": "turbo run codegen --filter=@acme/ui"}}"#,
        )
        .unwrap();
        assert!(!message(json!({"name": "@acme/db"})).contains("codegen script"));
        std::fs::write(
            project.path().join("package.json"),
            r#"{"scripts": {"codegen": "turbo run codegen --filter=@acme/db"}}"#,
        )
        .unwrap();
        assert!(message(json!({"name": "@acme/db"})).contains("(its codegen script"));
    }

    #[test]
    fn a_bundler_query_on_a_committed_file_needs_nothing_generated() {
        let project = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(project.path().join("x/src")).unwrap();
        std::fs::write(
            project.path().join("x/src/embed.ts"),
            "import css from \"./embed.css?inline\";\nimport raw from \"./shape.ts?raw\";\nexport { css, raw };",
        )
        .unwrap();
        let tracked: Vec<String> = ["x/src/embed.ts", "x/src/embed.css", "x/src/shape.ts"].map(String::from).to_vec();
        let manifest = json!({"name": "x", "scripts": {"tailwind": "tailwindcss --output ./src/tailwind.generated.css"}});
        assert_eq!(
            ungenerated(project.path(), &tracked, "x", &manifest, &["x/src/embed.ts".to_owned()]),
            None
        );
        // Nor is it followed: the imports of a module imported as text aren't the API's.
        std::fs::write(project.path().join("x/src/shape.ts"), "import { t } from \"./generated/types\";").unwrap();
        assert_eq!(
            ungenerated(project.path(), &tracked, "x", &manifest, &["x/src/embed.ts".to_owned()]),
            None
        );
    }
}
