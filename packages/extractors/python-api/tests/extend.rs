//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's conventions composed on top of the
//! built-in's default composition, through the public library alone, without changing the built-in. Its stages are
//! the example the README's "Extending" section shows.

use projections_extractor_python_api::{Options, Pipeline, STAGE_MODULES, STAGE_PARSE, Stage, defaults, extract};
use projections_extractor_sdk::{repository_files, spawn_bounded, testing};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const INIT: &str = "from .experimental import preview
from .markers import internal

__all__ = ['Client', 'Debugger', 'search', 'rebuild_index', 'preview']


def search(query: str) -> list[str]: ...


@internal
def rebuild_index() -> None: ...


class Client:
    def get(self, key: str) -> str: ...

    @internal
    def dump(self) -> dict: ...


@internal
class Debugger:
    def attach(self) -> None: ...
";

const MARKERS: &str = "def internal(declaration):
    return declaration
";

const PREVIEW: &str = "def preview(query: str) -> list[str]: ...
";

/// Leaves out the modules of every `experimental` subpackage: they ship, but aren't the API yet.
fn experimental() -> Stage {
    Stage::new("experimental", |api| {
        api.modules
            .retain(|module| !module.name.split('.').any(|part| part == "experimental"));
        Ok(())
    })
}

/// Hides the declarations decorated `@internal`, and what they contain.
fn internal() -> Stage {
    Stage::new("internal", |api| {
        api.retain(|declaration| {
            let decorators = declaration["data"]["contract"]["attributes"].as_array();
            !decorators.into_iter().flatten().any(|decorator| decorator == "@internal")
        });
        Ok(())
    })
}

/// The conventions on top of the built-in.
fn compose() -> Pipeline {
    defaults(&Options::default())
        .after(STAGE_MODULES, [experimental()])
        .after(STAGE_PARSE, [internal()])
}

fn collect(root: &Path, pipeline: Pipeline) -> anyhow::Result<Value> {
    let definition = json!({"id": "api", "extractor": "python-public-api", "inputs": {}});
    let path = std::env::var("PATH").unwrap_or_default();
    let cx = testing::context(root, definition)
        .with_files(repository_files(root).unwrap())
        .with_environment(BTreeMap::from([("PATH".to_owned(), path)]))
        .with_tools(|call| spawn_bounded(call.argv, call.cwd, call.stdin, call.environment, call.max_stdout));
    testing::extract(&cx, |cx| extract(cx, |_| pipeline))
}

fn ids(extraction: &Value) -> Vec<&str> {
    let entities = extraction["entities"].as_array().unwrap();
    entities.iter().map(|entity| entity["id"].as_str().unwrap()).collect()
}

fn project() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    for (path, source) in [
        ("pyproject.toml", "[project]\nname = \"acme\"\n"),
        ("acme/__init__.py", INIT),
        ("acme/markers.py", MARKERS),
        ("acme/experimental/__init__.py", PREVIEW),
    ] {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }
    root
}

#[test]
fn a_teams_conventions_compose_on_the_built_in() {
    let root = project();
    let root = projections_extractor_sdk::canonical(root.path()).unwrap();
    let built_in = collect(&root, defaults(&Options::default())).unwrap();
    let hidden = [
        "python:acme.experimental",
        "python:acme.preview",
        "python:acme.rebuild_index",
        "python:acme.Client.dump",
        "python:acme.Debugger",
        "python:acme.Debugger.attach",
    ];
    for id in hidden {
        assert!(ids(&built_in).contains(&id), "the built-in shows {id}: {:?}", ids(&built_in));
    }

    let extended = collect(&root, compose()).unwrap();
    for id in hidden {
        assert!(!ids(&extended).contains(&id), "{id} is hidden: {:?}", ids(&extended));
    }
    for relationship in extended["relationships"].as_array().unwrap() {
        for end in ["from", "to"] {
            let id = relationship[end].as_str().unwrap();
            assert!(ids(&extended).contains(&id), "{relationship} ends at a declaration it shows");
        }
    }
    // Everything else is the built-in's, as it draws it.
    let shown: Vec<&Value> = built_in["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| !hidden.contains(&entity["id"].as_str().unwrap()))
        .collect();
    let kept: Vec<&Value> = extended["entities"].as_array().unwrap().iter().collect();
    assert_eq!(kept, shown);
    assert!(ids(&extended).contains(&"python:acme.Client.get"));
    // What the package re-exports from a module left out isn't API either: not a re-export of an unknown module.
    assert!(!extended["entities"].to_string().contains("experimental"), "{extended}");
    assert_eq!(extended["metadata"], built_in["metadata"]);
}

#[test]
fn a_composition_naming_a_missing_stage_fails_naming_its_stages() {
    let root = project();
    let root = projections_extractor_sdk::canonical(root.path()).unwrap();
    let error = collect(&root, defaults(&Options::default()).after("imports", [internal()])).unwrap_err();
    assert!(
        format!("{error:#}").contains("a stage after `imports`, which it doesn't have; its stages are python-public-api/packages, python-public-api/modules, python-public-api/parse"),
        "{error:#}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let root = project();
    let root = projections_extractor_sdk::canonical(root.path()).unwrap();
    let error = collect(
        &root,
        defaults(&Options::default())
            .before(
                "python-public-api/packages",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .after("imports", [internal()]),
    )
    .unwrap_err();
    assert!(
        format!("{error:#}").contains("a stage after `imports`, which it doesn't have"),
        "{error:#}"
    );
}

#[test]
fn the_first_missing_stage_is_reported_and_cannot_be_left_out() {
    let composition = || {
        defaults(&Options::default())
            .replace("nope", Stage::new("mine", |_| Ok(())))
            .without("missing nope")
            .before("also-nope", vec![])
    };
    let checked = format!("{:#}", composition().check().unwrap_err());
    let root = project();
    let root = projections_extractor_sdk::canonical(root.path()).unwrap();
    let error = format!("{:#}", collect(&root, composition()).unwrap_err());
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}
