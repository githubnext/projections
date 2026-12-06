//! `go-public-api` proposals. A root `go.mod` gets the extractor's one proposal, which loads the root module. Otherwise
//! `go list` at the root finds no module, so each module below it is proposed on its own, with `inputs.module` set to
//! its directory.
//!
//! A root module that is a server or a CLI often keeps the API people import in a module below it (`api/`, `sdk/`), so
//! beside the root, the modules below it that look published are proposed too: those the root `go.mod` requires or
//! replaces, or that have their own version tags (`<directory>/vX.Y.Z`). Tools' modules that nothing requires and that
//! have no tags aren't. When the root module is a program (a `main` package at the root, or only commands under `cmd/`
//! and packages under `internal/`), those libraries come before it.

use serde_json::{Value, json};
use std::path::Path;

use super::{candidate, slug};

pub(super) const EXTRACTOR: &str = "go-public-api";

/// The proposals for the detected `go.mod` files `matched` (pattern, file) of the project at `root`, whose `files`
/// hold its Go sources; `tags` lists the repository's tags, read only when the root has a `go.mod`.
/// `None` for another extractor, or when the root has a `go.mod` and no module below it looks published, which
/// leaves the extractor's own proposal.
pub(super) fn candidates(
    root: &Path,
    descriptor: &Value,
    matched: &[(&str, &String)],
    files: &[String],
    authored: &[&Value],
    tags: impl Tags,
) -> Option<Vec<Value>> {
    if descriptor["id"] != EXTRACTOR {
        return None;
    }
    let nested: Vec<(&str, &String, &str)> = matched
        .iter()
        .filter_map(|(pattern, file)| Some((*pattern, *file, file.strip_suffix("/go.mod")?)))
        .collect();
    let rooted = matched.iter().any(|(_, file)| file.as_str() == "go.mod");
    let project = crate::project::directory(root);
    let proposed: Vec<(&str, &String, &str)> = if rooted {
        let required = Requirements::read(&std::fs::read_to_string(project.join("go.mod")).ok()?);
        let tags = tags.list(root);
        let published: Vec<_> = nested
            .iter()
            .copied()
            .filter(|(_, file, module)| {
                let path = std::fs::read_to_string(project.join(file)).ok().and_then(|text| module_path(&text));
                required.includes(path.as_deref(), module) || tagged(&tags, &crate::project::path(module))
            })
            .collect();
        if published.is_empty() {
            return None;
        }
        published
    } else {
        nested.clone()
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut proposals: Vec<Value> = proposed
        .iter()
        .map(|(pattern, file, module)| {
            let name = module.rsplit('/').next().unwrap_or(module);
            // The directory's name, else its path, else its path numbered: never an ID already given.
            let id = [slug(name), slug(module)]
                .into_iter()
                .chain((2..).map(|number| format!("{}-{number}", slug(module))))
                .map(|suffix| format!("{EXTRACTOR}-{suffix}"))
                .find(|id| seen.insert(id.clone()))
                .unwrap_or_default();
            let mut definition = descriptor["template"].clone();
            definition["id"] = json!(id);
            definition["title"] = json!(format!("{}: {module}", descriptor["title"].as_str().unwrap_or(EXTRACTOR)));
            definition["inputs"]["module"] = json!(module);
            let adopted = authored
                .iter()
                .find(|item| item["id"] == id.as_str() || (item["extractor"] == EXTRACTOR && self::module(&item["inputs"]) == *module))
                .and_then(|item| item["id"].as_str());
            let basis = json!({"pattern": pattern, "count": 1, "examples": [file], "file": file, "project": module});
            candidate(descriptor, &id, basis, adopted, definition)
        })
        .collect();
    if rooted {
        let adopted = authored
            .iter()
            .find(|item| item["id"] == EXTRACTOR || (item["extractor"] == EXTRACTOR && self::module(&item["inputs"]) == "."))
            .and_then(|item| item["id"].as_str());
        let basis = json!({"pattern": "go.mod", "count": 1, "examples": ["go.mod"], "file": "go.mod", "project": ""});
        let main = candidate(descriptor, EXTRACTOR, basis, adopted, descriptor["template"].clone());
        let modules: Vec<&str> = nested.iter().map(|(_, _, module)| *module).collect();
        if program(&project, files, &modules) {
            proposals.push(main);
        } else {
            proposals.insert(0, main);
        }
    }
    Some(proposals)
}

/// The repository's tags, which [`candidates`] reads only when it needs them.
pub(super) trait Tags {
    fn list(self, root: &Path) -> Vec<String>;
}

impl Tags for &crate::runtime::Runner {
    /// Git's list. Tags only add proposals, so when Git can't list them (a shallow clone's missing objects, say)
    /// there are none, and the modules the root `go.mod` names are still proposed.
    fn list(self, root: &Path) -> Vec<String> {
        match self.git(root, &["tag", "--list"], None, 64 * 1024 * 1024) {
            Ok(listed) => String::from_utf8_lossy(&listed).lines().map(str::to_owned).collect(),
            Err(_) => Vec::new(),
        }
    }
}

impl Tags for Vec<String> {
    fn list(self, _: &Path) -> Vec<String> {
        self
    }
}

/// The module path a `go.mod` declares.
fn module_path(text: &str) -> Option<String> {
    text.lines()
        .map(|line| line.split("//").next().unwrap_or_default().trim())
        .find_map(|line| line.strip_prefix("module"))
        .filter(|rest| rest.starts_with([' ', '\t']))
        .map(unquoted)
        .filter(|path| !path.is_empty())
}

fn unquoted(text: &str) -> String {
    text.trim().trim_matches(['"', '`']).to_owned()
}

/// What the root `go.mod` requires and replaces.
#[derive(Debug, Default)]
struct Requirements {
    /// Module paths it requires, and those its replacements replace.
    paths: Vec<String>,
    /// Local directories its replacements point to (`=> ./api`), relative to the root.
    directories: Vec<String>,
}

impl Requirements {
    fn read(text: &str) -> Self {
        let mut requirements = Self::default();
        let mut block: Option<&str> = None;
        for line in text.lines() {
            let line = line.split("//").next().unwrap_or_default().trim();
            let (directive, entry) = if let Some(directive) = block {
                if line == ")" {
                    block = None;
                    continue;
                }
                (directive, line)
            } else {
                let Some((directive, rest)) = line.split_once([' ', '\t']) else {
                    continue;
                };
                if rest.trim() == "(" {
                    block = Some(directive);
                    continue;
                }
                (directive, rest.trim())
            };
            match (directive, entry) {
                ("require", entry) => requirements.paths.extend(entry.split_whitespace().next().map(unquoted)),
                ("replace", entry) => {
                    let Some((old, new)) = entry.split_once("=>") else {
                        continue;
                    };
                    requirements.paths.extend(old.split_whitespace().next().map(unquoted));
                    let new = new.split_whitespace().next().map(unquoted).unwrap_or_default();
                    // A local directory, not a module path.
                    if new.starts_with('.')
                        && let Ok(directory) = projections_extractor_sdk::repository_path(&new)
                    {
                        requirements.directories.push(directory);
                    }
                }
                _ => {}
            }
        }
        requirements
    }

    /// Whether the module at `directory` with module path `path` is required or replaced.
    fn includes(&self, path: Option<&str>, directory: &str) -> bool {
        path.is_some_and(|path| self.paths.iter().any(|required| required == path))
            || self.directories.iter().any(|replacement| replacement == directory)
    }
}

/// Whether `tags` hold a version of the module at the repository-relative `directory`: `<directory>/vX.Y.Z`.
fn tagged(tags: &[String], directory: &str) -> bool {
    let version = regex::Regex::new(r"^v[0-9]+\.[0-9]+\.[0-9]+").expect("a valid expression");
    let prefix = format!("{directory}/");
    tags.iter()
        .filter_map(|tag| tag.strip_prefix(&prefix))
        .any(|rest| version.is_match(rest))
}

/// Whether the root module of the project at `project` is a program rather than a library: its root package is
/// `main`, or each of its packages is a command under `cmd/`, internal, or `main`. `files` are the project's files and
/// `nested` the directories of the modules below the root, whose files aren't the root module's.
fn program(project: &Path, files: &[String], nested: &[&str]) -> bool {
    let sources: Vec<&String> = files
        .iter()
        .filter(|file| file.ends_with(".go") && !file.ends_with("_test.go"))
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
        .filter(|file| !file.starts_with("cmd/") && !file.split('/').any(|segment| segment == "internal"))
        .any(|file| package(file).is_some_and(|name| name != "main"))
}

/// The package a Go source file declares; `None` for one the build ignores (`//go:build ignore`, as a generator's
/// `package main` beside a library has).
fn package(text: &str) -> Option<String> {
    for line in text.lines().map(str::trim) {
        if (line.starts_with("//go:build") || line.starts_with("// +build")) && line.split_whitespace().any(|word| word == "ignore") {
            return None;
        }
        if let Some(name) = line.strip_prefix("package ") {
            return name.split_whitespace().next().map(str::to_owned);
        }
    }
    None
}

/// The module directory a definition with `inputs` reads, spelled as the extractor resolves it (`services/./api/` is
/// `services/api`), and `.` for the root; an invalid `module` stays as written, matching only itself.
pub(super) fn module(inputs: &Value) -> String {
    let Some(module) = inputs.get("module").and_then(Value::as_str) else {
        return ".".into();
    };
    match projections_extractor_sdk::repository_path(module) {
        Ok(module) if module.is_empty() => ".".into(),
        Ok(module) => module,
        Err(_) => module.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn descriptor() -> Value {
        crate::extractors::catalog()["extractors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == EXTRACTOR)
            .unwrap()
            .clone()
    }

    /// A project of `files` (path, text) in a temporary directory, with the paths it lists.
    fn project(files: &[(&str, &str)]) -> (tempfile::TempDir, Vec<String>) {
        let root = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        (root, files.iter().map(|(path, _)| (*path).to_owned()).collect())
    }

    fn detected(files: &[String]) -> Vec<(&str, &String)> {
        files
            .iter()
            .filter(|file| file.rsplit('/').next() == Some("go.mod"))
            .map(|file| ("**/go.mod", file))
            .collect()
    }

    fn ids(found: &[Value]) -> Vec<&str> {
        found.iter().map(|candidate| candidate["id"].as_str().unwrap()).collect()
    }

    #[test]
    fn modules_below_the_root_are_each_proposed_with_their_directory() {
        // A polyglot repository with its Go module under samples/.
        let (root, files) = project(&[
            ("samples/golang-api/go.mod", "module example.com/samples\n"),
            ("services/api/go.mod", "module example.com/api\n"),
            ("tools/api/go.mod", "module example.com/tools\n"),
        ]);
        let matched = detected(&files);
        let found = candidates(root.path(), &descriptor(), &matched, &files, &[], Vec::new()).unwrap();
        assert_eq!(
            ids(&found),
            ["go-public-api-golang-api", "go-public-api-api", "go-public-api-tools-api"]
        );
        let first = &found[0];
        assert_eq!(first["definition"]["inputs"], json!({"module": "samples/golang-api"}));
        assert_eq!(first["definition"]["id"], "go-public-api-golang-api");
        assert_eq!(first["definition"]["title"], "Go public API: samples/golang-api");
        // The template's grants and timeout carry over.
        assert_eq!(first["definition"]["execution"], descriptor()["template"]["execution"]);
        assert_eq!(first["basis"]["file"], "samples/golang-api/go.mod");
        assert_eq!(first["basis"]["project"], "samples/golang-api");
        assert!(first["adopted"].is_null());
        // A definition reading the same module, however it spells it, adopts it.
        let mine = json!({"id": "mine", "extractor": EXTRACTOR, "inputs": {"module": "./services/./api//"}});
        let found = candidates(root.path(), &descriptor(), &matched, &files, &[&mine], Vec::new()).unwrap();
        assert_eq!(found[1]["adopted"], "mine");
        assert!(found[0]["adopted"].is_null());
    }

    #[test]
    fn a_root_module_keeps_the_extractors_own_proposal_beside_unpublished_modules() {
        // A tools module nothing requires, with no tags of its own (another module's don't count).
        let (root, files) = project(&[
            (
                "go.mod",
                "module example.com/server\n\nrequire (\n\tgolang.org/x/tools v0.1.0 // indirect\n)\n",
            ),
            ("main.go", "package main\n"),
            ("tools/go.mod", "module example.com/server/tools\n"),
        ]);
        let matched = detected(&files);
        let tags = vec!["v1.0.0".to_owned(), "tool/v1.0.0".to_owned(), "tools/v1".to_owned()];
        assert!(candidates(root.path(), &descriptor(), &matched, &files, &[], tags).is_none());
        let other = json!({"id": "rust-public-api"});
        assert!(candidates(root.path(), &other, &matched[1..], &files, &[], Vec::new()).is_none());
    }

    #[test]
    fn published_modules_below_a_program_come_before_it() {
        let (root, files) = project(&[
            (
                "go.mod",
                "module example.com/server\n\ngo 1.24\n\nrequire (\n\texample.com/server/api v1.2.0\n\tgolang.org/x/sync v0.1.0\n)\n\nreplace example.com/server/sdk => ./sdk\n",
            ),
            ("cmd/server/main.go", "package main\n"),
            ("internal/store/store.go", "package store\n"),
            ("api/go.mod", "module example.com/server/api\n"),
            ("api/types.go", "package api\n"),
            ("client/go.mod", "module \"example.com/client\"\n"),
            ("sdk/go.mod", "module example.com/sdk\n"),
            ("hack/tools/go.mod", "module example.com/server/hack/tools\n"),
        ]);
        let matched = detected(&files);
        // Required, tagged, replaced; the tools module is left out.
        let tags = vec!["client/v0.3.1-rc.1".to_owned(), "hack/tools/vnext".to_owned()];
        let found = candidates(root.path(), &descriptor(), &matched, &files, &[], tags).unwrap();
        assert_eq!(
            ids(&found),
            ["go-public-api-api", "go-public-api-client", "go-public-api-sdk", "go-public-api"]
        );
        assert_eq!(found[1]["definition"]["inputs"], json!({"module": "client"}));
        // The root's own proposal reads the root module, and counts as one project among them.
        let main = &found[3];
        assert_eq!(main["definition"], descriptor()["template"]);
        assert_eq!(main["basis"]["file"], "go.mod");
        assert_eq!(main["basis"]["project"], "");
        assert!(main["adopted"].is_null());
        let mine = json!({"id": "mine", "extractor": EXTRACTOR, "inputs": {"module": "./"}});
        let found = candidates(root.path(), &descriptor(), &matched, &files, &[&mine], Vec::new()).unwrap();
        assert_eq!(found.last().unwrap()["adopted"], "mine");
    }

    #[test]
    fn a_root_library_comes_before_the_modules_below_it() {
        let (root, files) = project(&[
            ("go.mod", "module example.com/lib\n\nreplace example.com/lib/otel => ./otel\n"),
            ("lib.go", "package lib\n"),
            // A generator the build ignores doesn't make the root a program.
            ("gen.go", "//go:build ignore\n\npackage main\n"),
            ("otel/go.mod", "module example.com/lib/otel\n"),
        ]);
        let matched = detected(&files);
        let found = candidates(root.path(), &descriptor(), &matched, &files, &[], Vec::new()).unwrap();
        assert_eq!(ids(&found), ["go-public-api", "go-public-api-otel"]);
    }

    #[test]
    fn a_root_package_main_is_a_program() {
        let (root, files) = project(&[
            ("main.go", "// Command server.\npackage main\n"),
            ("pkg/util/util.go", "package util\n"),
        ]);
        assert!(program(root.path(), &files, &[]));
        let (root, files) = project(&[("cmd/a/main.go", "package main\n"), ("pkg/util/util.go", "package util\n")]);
        assert!(!program(root.path(), &files, &[]));
        // A library's packages in a module below the root are that module's.
        assert!(program(root.path(), &files, &["pkg"]));
    }
}
