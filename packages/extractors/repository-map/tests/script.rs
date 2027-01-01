//! Starlark scripts that compose the built-in (experimental, decision 0210): the conformance test (a script's convention
//! gives exactly the extraction the same stage in Rust does), what a script may change of what the revision's files
//! say, and where its failures point.

use projections_extractor_repository_layout::script::{Script, collect_script};
use projections_extractor_repository_layout::{STAGE_TREE, Stage, defaults, extract};
use projections_extractor_sdk::testing::Process;
use projections_extractor_sdk::{Context, Diagnostic, Failed, repository_files};
use serde_json::{Value, json};
use std::fs;

/// A team's repository: its services and web app, a generated schema, and its README.
const FILES: [&str; 6] = [
    "README.md",
    "services/billing/invoice.rs",
    "services/billing/generated/schema.rs",
    "services/billing/generated/nested/generated/output.rs",
    "services/orders/order.rs",
    "web/app.ts",
];

/// What `run` makes of a repository with [`FILES`] and `more`, in a run `trusted` or not: the normalized extraction as
/// the extractor writes it, or its failure, and the warnings either way.
fn run_with(more: &[&str], trusted: bool, run: impl FnOnce(&Context) -> anyhow::Result<Value>) -> (anyhow::Result<Value>, Vec<Diagnostic>) {
    let root = tempfile::tempdir().unwrap();
    for path in FILES.iter().chain(more) {
        let full = root.path().join(path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(full, "text\n").unwrap();
    }
    let definition = json!({"id": "map", "extractor": "repository-map", "inputs": {"lines": true}});
    let process = Process {
        trusted,
        ..Process::new(root.path())
    };
    let context = process
        .context(root.path(), definition)
        .with_files(repository_files(root.path()).unwrap());
    let extraction = run(&context)
        .and_then(|extraction| context.finish(extraction))
        .map(|extraction| projections_engine::normalize(&extraction, "").unwrap());
    (extraction, context.warnings())
}

fn run_on(trusted: bool, run: impl FnOnce(&Context) -> anyhow::Result<Value>) -> (anyhow::Result<Value>, Vec<Diagnostic>) {
    run_with(&[], trusted, run)
}

fn script(source: &str) -> Script {
    Script {
        path: "extract.star".to_owned(),
        source: source.to_owned(),
    }
}

/// The extraction `source`, a script named `extract.star`, composes, in a trusted run.
fn scripted(source: &str) -> (anyhow::Result<Value>, Vec<Diagnostic>) {
    run_on(true, |cx| collect_script(cx, &script(source)))
}

/// The first diagnostic of the failure `source` ends with.
fn first(source: &str) -> Diagnostic {
    let error = scripted(source).0.expect_err("the script should fail");
    let failed = error
        .downcast_ref::<Failed>()
        .unwrap_or_else(|| panic!("not a reported failure: {error:#}"));
    failed.first.clone().expect("a first diagnostic")
}

/// The entity `id`, or `None`.
fn entity<'e>(extraction: &'e Value, id: &str) -> Option<&'e Value> {
    extraction["entities"].as_array().unwrap().iter().find(|entity| entity["id"] == id)
}

/// A team's convention: each file shows the team that owns it, by the longest prefix of its path.
const OWNERS: &str = r#"load("@projections/repository-layout", "layout")
load("@projections/sdk/extractor", "stage")

OWNERS = [("services/billing/", "billing"), ("services/", "platform"), ("web/", "storefront")]

def pipeline(options, inputs):
    return layout.defaults(options).after(layout.TREE, stage("acme/owners", owners))

def owners(context):
    for file in context.entities(kind = "file"):
        for prefix, team in OWNERS:
            if file["data"]["path"].startswith(prefix):
                context.value(file["id"], "owner", team)
                break
"#;

/// [`OWNERS`] as a Rust stage.
fn owners() -> Stage {
    const OWNERS: [(&str, &str); 3] = [("services/billing/", "billing"), ("services/", "platform"), ("web/", "storefront")];
    Stage::new("acme/owners", |layout| {
        for entity in layout.entities.iter_mut().filter(|entity| entity["kind"] == "file") {
            let path = entity["data"]["path"].as_str().unwrap().to_owned();
            if let Some((_, team)) = OWNERS.iter().find(|(prefix, _)| path.starts_with(prefix)) {
                entity["data"]["owner"] = json!(team);
            }
        }
        Ok(())
    })
}

#[test]
fn a_script_composes_the_same_extraction_as_the_same_stage_in_rust() {
    let (script, _) = scripted(OWNERS);
    let (rust, _) = run_on(true, |cx| extract(cx, |options| defaults(options).after(STAGE_TREE, [owners()])));
    let script = script.unwrap();
    assert_eq!(script, rust.unwrap());
    let invoice = entity(&script, "file:services/billing/invoice.rs").unwrap();
    assert_eq!(invoice["data"]["owner"], "billing");
    assert_eq!(invoice["data"]["lines"], 1);
}

#[test]
fn a_script_removes_a_directory_with_everything_in_it() {
    let (extraction, _) = scripted(
        r#"load("@projections/repository-layout", "layout")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return layout.defaults(options).after(layout.TREE, stage("acme/generated", generated))

def generated(context):
    for directory in context.entities(kind = "directory"):
        if directory["label"] == "generated" and context.entity(directory["id"]):
            context.remove(directory["id"])
"#,
    );
    let extraction = extraction.unwrap();
    assert!(
        entity(&extraction, "directory:services/billing/generated").is_none(),
        "{extraction}"
    );
    assert!(
        entity(&extraction, "file:services/billing/generated/schema.rs").is_none(),
        "{extraction}"
    );
    assert!(entity(&extraction, "file:services/billing/invoice.rs").is_some(), "{extraction}");
}

#[test]
fn a_script_adds_its_own_values_but_never_changes_what_the_files_say() {
    // What the revision's files say of a file is never a script's.
    let failed = first(
        r#"load("@projections/repository-layout", "layout")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return layout.defaults(options).after(layout.TREE, stage("acme/rewrite", rewrite))

def rewrite(context):
    context.value("file:web/app.ts", "size", 0)
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("\"size\" is a value"), "{}", failed.message);

    // Nor does it draw what contains what: the tree is the revision's directories.
    let failed = first(
        r#"load("@projections/repository-layout", "layout")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return layout.defaults(options).after(layout.TREE, stage("acme/move", move))

def move(context):
    context.relate("contains", "directory:web", "file:README.md")
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(
        failed.message.contains("draws every \"contains\" relationship"),
        "{}",
        failed.message
    );

    // Nor take an ID the built-in gives a file, as one another revision draws.
    let failed = first(
        r#"load("@projections/repository-layout", "layout")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return layout.defaults(options).after(layout.TREE, stage("acme/add", add))

def add(context):
    context.add({"id": "file:web/other.ts", "kind": "file", "label": "other.ts"})
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
}

#[test]
fn what_a_script_gets_wrong_fails_at_its_line() {
    let failed = first(
        r#"load("@projections/repository-layout", "layout")
load("@projections/sdk/extractor", "stage")

def pipeline(options, inputs):
    return layout.defaults(options).before(layout.TREE, stage("acme/early", early))

def early(context):
    context.entities()
"#,
    );
    assert_eq!(failed.line, Some(8), "{}", failed.message);
    assert!(failed.message.contains("put this stage after it"), "{}", failed.message);

    // A factory reads its options as the definition's inputs of the same names.
    let failed = first(
        "load('@projections/repository-layout', 'layout')\n\ndef pipeline(options, inputs):\n    return [layout.files(include = 'src')]\n",
    );
    assert_eq!(failed.line, Some(4), "{}", failed.message);
    assert!(failed.message.contains("inputs.include"), "{}", failed.message);
}

#[test]
fn a_script_runs_only_when_the_run_is_trusted() {
    let (result, _) = run_on(false, |cx| collect_script(cx, &script("fail('never runs')\n")));
    let error = format!("{:#}", result.unwrap_err());
    assert!(error.contains("--trust"), "{error}");
}

#[test]
fn a_path_that_starts_with_the_integer_mark_is_written_as_the_revision_has_it() {
    let (extraction, _) = run_with(&["\u{E000}1/\u{E000}2"], true, |cx| extract(cx, defaults));
    let extraction = extraction.unwrap();
    let directory = entity(&extraction, "directory:\u{E000}1").unwrap_or_else(|| panic!("{extraction}"));
    assert_eq!(directory["data"]["path"], json!("\u{E000}1"));
    let file = entity(&extraction, "file:\u{E000}1/\u{E000}2").unwrap_or_else(|| panic!("{extraction}"));
    assert_eq!(file["data"]["path"], json!("\u{E000}1/\u{E000}2"));
}

/// The files of a large repository, in directories of [`FILES_PER_DIRECTORY`].
const FILE_COUNT: usize = 50_000;

/// How many files each directory of the large repository holds.
const FILES_PER_DIRECTORY: usize = 1_000;

/// How many times longer changing each of [`FILE_COUNT`] files may take than reading them: about 1.2 as each method
/// finds an entity at once, and over 100 when each scanned the entities again. Against the read in the same run, it
/// holds on a busy runner too.
const MAX_SLOWER: u32 = 10;

#[test]
fn a_convention_over_every_file_of_a_large_repository_takes_time_in_proportion_to_it() {
    let root = tempfile::tempdir().unwrap();
    for directory in 0..FILE_COUNT / FILES_PER_DIRECTORY {
        let directory = root.path().join(format!("d{directory:02}"));
        fs::create_dir(&directory).unwrap();
        for n in 0..FILES_PER_DIRECTORY {
            fs::write(directory.join(format!("f{n:04}.txt")), "x\n").unwrap();
        }
    }
    let timed = |body: &str| {
        let script = script(&format!(
            "load('@projections/repository-layout', 'layout')\nload('@projections/sdk/extractor', 'stage')\n\ndef pipeline(options, inputs):\n    return layout.defaults(options).after(layout.TREE, stage('acme/each', each))\n\ndef each(context):\n    for n, file in enumerate(context.entities(kind = 'file')):\n        {body}\n"
        ));
        let definition = json!({"id": "map", "extractor": "repository-map", "execution": {"maxEntities": 2 * FILE_COUNT}});
        let process = Process {
            trusted: true,
            ..Process::new(root.path())
        };
        let cx = process
            .context(root.path(), definition)
            .with_files(repository_files(root.path()).unwrap());
        let started = std::time::Instant::now();
        let extraction = collect_script(&cx, &script).unwrap();
        (started.elapsed(), extraction)
    };
    let (read, _) = timed("pass");
    let (changing, extraction) =
        timed("context.value(file['id'], 'owner', 'web')\n        if n % 2:\n            context.remove(file['id'])");
    let files = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| entity["kind"] == "file");
    assert!(files.clone().all(|file| file["data"]["owner"] == "web"));
    assert_eq!(files.count(), FILE_COUNT / 2);
    // Setting a value on every file and removing every other one takes little longer than reading them.
    assert!(changing < read * MAX_SLOWER, "{changing:?}, reading {read:?}");
}

#[test]
fn the_readme_s_script_runs() {
    let readme = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/README.md")).unwrap();
    let block = readme
        .split("```python\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("the README's script");
    let (extraction, _) = scripted(block);
    let extraction = extraction.unwrap();
    assert!(
        extraction["entities"].as_array().is_some_and(|entities| !entities.is_empty()),
        "{extraction}"
    );
}
