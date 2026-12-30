//! `go-cli/v1` and `v2` are one command-line tool's `go.mod` a year apart, and
//! `go.mod.json` beside each is the go command's own reading of it
//! (`go mod edit -json`). Between them the tool moves to Go 1.24, upgrades
//! lipgloss across a major version (same module path, so one modified
//! package), moves go-github from v62 to v72 (a new module path, so another
//! package), drops its cobra fork, adds an in-repository module by a
//! directory replacement, excludes a viper release and declares a tool.
//! Regenerate the golden extraction with
//! `PROJECTIONS_UPDATE_GOLDEN=1 cargo test -p projections-extractor-go-dependencies`.

use projections_extractor_go_dependencies::collect;
use projections_extractor_sdk::testing::{self, golden};
use projections_extractor_sdk::{Context, Diagnostic, Failed, Summaries, repository_files};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

/// The committed fixtures.
fn committed() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// A copy of the fixtures with each `*.fixture` file under its real name. They are committed as `*.fixture` because
/// GitHub's dependency graph would otherwise read their old pins, and the advisories since published for them, as this
/// repository's own dependencies.
fn fixtures() -> tempfile::TempDir {
    fn copy(from: &Path, to: &Path) {
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let name = entry.file_name().into_string().unwrap();
            if entry.file_type().unwrap().is_dir() {
                fs::create_dir_all(to.join(&name)).unwrap();
                copy(&entry.path(), &to.join(&name));
            } else {
                fs::copy(entry.path(), to.join(name.strip_suffix(".fixture").unwrap_or(&name))).unwrap();
            }
        }
    }
    let copied = tempfile::tempdir().unwrap();
    copy(&committed(), copied.path());
    copied
}

fn context(root: &Path, inputs: Value) -> Context {
    let files = repository_files(root).unwrap();
    let definition = json!({"id": "go", "extractor": "go-dependencies", "inputs": inputs});
    testing::context(root, definition).with_files(files)
}

fn extract(module: &str) -> Value {
    let fixtures = fixtures();
    testing::extract(&context(fixtures.path(), json!({"module": module})), collect).unwrap()
}

fn entity<'a>(extraction: &'a Value, id: &str) -> Option<&'a Value> {
    extraction["entities"].as_array().unwrap().iter().find(|entity| entity["id"] == id)
}

fn edge<'a>(extraction: &'a Value, to: &str) -> Option<&'a Value> {
    extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .find(|relationship| relationship["from"] == "project-root" && relationship["to"] == to)
}

#[test]
fn reads_go_mod_as_the_go_command_does() {
    for revision in ["v1", "v2"] {
        let extraction = extract(&format!("go-cli/{revision}"));
        let go: Value =
            serde_json::from_str(&fs::read_to_string(committed().join(format!("go-cli/{revision}/go.mod.json"))).unwrap()).unwrap();
        let root = entity(&extraction, "project-root").unwrap();
        assert_eq!(root["label"], go["Module"]["Path"]);
        assert_eq!(root["data"]["go"], go["Go"]);
        assert_eq!(root["data"]["toolchain"], go["Toolchain"]);
        let requires = go["Require"].as_array().unwrap();
        assert_eq!(extraction["relationships"].as_array().unwrap().len(), requires.len());
        for require in requires {
            let id = format!("package:{}", require["Path"].as_str().unwrap().replace('/', "%2F"));
            let package = entity(&extraction, &id).unwrap_or_else(|| panic!("no {id}"));
            assert_eq!(package["data"]["version"], require["Version"]);
            let indirect = require["Indirect"].as_bool().unwrap_or(false);
            let requirement = &edge(&extraction, &id).unwrap()["data"];
            assert_eq!(requirement.get("indirect").is_some(), indirect, "{id}");
            // The requirement carries the version it requires, so a bump changes it too.
            assert_eq!(requirement["version"], require["Version"], "{id}");
        }
        let excludes: Vec<String> = go["Exclude"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|e| format!("{}@{}", e["Path"].as_str().unwrap(), e["Version"].as_str().unwrap()))
            .collect();
        assert_eq!(root["data"].get("exclude").cloned().unwrap_or(json!([])), json!(excludes));
        let tools: Vec<&Value> = go["Tool"].as_array().into_iter().flatten().map(|t| &t["Path"]).collect();
        assert_eq!(root["data"].get("tools").cloned().unwrap_or(json!([])), json!(tools));
    }
}

#[test]
fn direct_and_indirect_requirements_and_replacements() {
    let extraction = extract("go-cli/v2");
    golden(&committed().join("go-cli.expected.json"), &extraction);
    assert_eq!(
        edge(&extraction, "package:github.com%2Fspf13%2Fcobra").unwrap()["data"],
        json!({"version": "v1.9.1"})
    );
    assert_eq!(
        edge(&extraction, "package:golang.org%2Fx%2Fsys").unwrap()["data"],
        json!({"version": "v0.31.0", "indirect": true})
    );
    // A directory replacement: the module's source is in the repository, at the version go.mod requires.
    assert_eq!(
        entity(&extraction, "package:github.com%2Fexample%2Fledger%2Finternal%2Fschema").unwrap()["data"],
        json!({"version": "v0.0.0", "replace": "./internal/schema"})
    );
    let before = extract("go-cli/v1");
    assert_eq!(
        entity(&before, "package:github.com%2Fspf13%2Fcobra").unwrap()["data"],
        json!({"version": "v1.8.1", "replace": "github.com/example/cobra v1.8.1-ledger.1"})
    );
}

#[test]
fn an_update_within_a_module_path_is_one_modified_package_and_a_new_major_path_another() {
    let (before, after) = (extract("go-cli/v1"), extract("go-cli/v2"));
    let lipgloss = "package:github.com%2Fcharmbracelet%2Flipgloss";
    assert_eq!(entity(&before, lipgloss).unwrap()["data"]["version"], "v0.12.1");
    assert_eq!(entity(&after, lipgloss).unwrap()["data"]["version"], "v1.1.0");
    // From v2 on the major version is in the module path: v62 and v72 are different modules, as they are to Go.
    assert!(entity(&before, "package:github.com%2Fgoogle%2Fgo-github%2Fv62").is_some());
    assert!(entity(&after, "package:github.com%2Fgoogle%2Fgo-github%2Fv62").is_none());
    assert!(entity(&after, "package:github.com%2Fgoogle%2Fgo-github%2Fv72").is_some());
    assert_eq!(entity(&before, "project-root").unwrap()["data"]["go"], "1.22");
    assert_eq!(entity(&after, "project-root").unwrap()["data"]["go"], "1.24.0");
}

#[test]
fn a_revision_without_the_module_is_absent() {
    let fixtures = fixtures();
    let cx = context(fixtures.path(), json!({"module": "go-cli/v3"}));
    let extraction = testing::extract(&cx, collect).unwrap();
    assert_eq!(extraction["presence"], "absent");
    assert_eq!(extraction["missingInputs"], json!(["go-cli/v3/go.mod"]));
}

#[test]
fn a_go_mod_that_doesnt_parse_names_the_directive_and_what_to_do() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("go.mod"), "module example.com/broken\nrequire example.com/a\n").unwrap();
    let error = testing::extract(&context(root.path(), json!({})), collect).unwrap_err();
    // Its summary is the built-in's own words; the directive is its first error, at its line.
    let failed = Failed::summarized(&error, Summaries::Sdk);
    assert_eq!(
        failed.summary,
        "go.mod doesn't parse as the go command reads it: fix the directive the first error names"
    );
    assert_eq!(
        failed.first,
        Some(Diagnostic::new("malformed require directive").at("go.mod", Some(2)))
    );
}

#[test]
fn a_version_that_starts_with_the_integer_mark_is_written_as_go_mod_has_it_beside_what_an_earlier_stage_drew() {
    use projections_extractor_go_modules::{STAGE_GRAPH, Stage, defaults, extract};
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    fs::write(
        root.join("go.mod"),
        "module example.com/app\n\ngo 1.22\n\nrequire example.com/odd \u{E000}1\n",
    )
    .unwrap();
    let definition = json!({"id": "go", "extractor": "go-dependencies", "inputs": {}});
    let cx: Context = testing::context(root, definition).with_files(vec!["go.mod".to_owned()]);
    // Drawn before the graph stage, and sorted after every package the graph stage draws.
    let team = Stage::new("acme/team", |modules| {
        modules
            .entities
            .push(json!({"id": "z:team", "kind": "team", "label": "team", "data": {}}));
        Ok(())
    });
    let extraction = extract(&cx, |options| defaults(options).before(STAGE_GRAPH, [team])).unwrap();
    let extraction = cx.finish(extraction).unwrap();
    let odd = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entity| entity["label"] == "example.com/odd")
        .unwrap_or_else(|| panic!("{extraction}"));
    assert_eq!(odd["data"]["version"], "\u{E000}1", "{odd}");
    let requirement = extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .find(|relationship| relationship["to"] == odd["id"])
        .unwrap_or_else(|| panic!("{extraction}"));
    assert_eq!(requirement["data"]["version"], "\u{E000}1", "{requirement}");
}

#[test]
fn what_an_earlier_stage_puts_in_a_requirement_s_data_is_written_as_it_put_it() {
    use projections_extractor_go_modules::{STAGE_GRAPH, Stage, defaults, extract};
    let root = tempfile::tempdir().unwrap();
    let root = root.path();
    fs::write(
        root.join("go.mod"),
        "module example.com/app\n\ngo 1.22\n\nrequire example.com/big v1.0.0\n",
    )
    .unwrap();
    let definition = json!({"id": "go", "extractor": "go-dependencies", "inputs": {}});
    let cx: Context = testing::context(root, definition).with_files(vec!["go.mod".to_owned()]);
    // A team's stage: data in the form `numbers::parse` gives, an integer past 64 bits and a string with the mark.
    let downloads = Stage::new("acme/downloads", |modules| {
        for requirement in &mut modules.requirements {
            let data = projections_extractor_sdk::numbers::parse(r#"{"downloads": 18446744073709551616, "tag": "\uE0001"}"#)?;
            requirement.data.extend(data.as_object().unwrap().clone());
        }
        Ok(())
    });
    let extraction = extract(&cx, |options| defaults(options).before(STAGE_GRAPH, [downloads])).unwrap();
    let extraction = cx.finish(extraction).unwrap();
    let big = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entity| entity["label"] == "example.com/big")
        .unwrap_or_else(|| panic!("{extraction}"));
    assert_eq!(big["data"]["downloads"], json!({"exactNumber": "18446744073709551616"}), "{big}");
    assert_eq!(big["data"]["tag"], "\u{E000}1", "{big}");
}
