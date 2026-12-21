//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's conventions composed on top of the
//! built-in's default composition, through the public library alone, without changing the built-in. Its stages are the
//! example the README's "Extending" section shows. It starts the `mcp-server` built-in's fixture server with Node.

use projections_extractor_mcp::{Options, Pipeline, STAGE_ENTITIES, STAGE_LIST, Stage, defaults, extract};
use projections_extractor_sdk::testing;
use serde_json::{Map, Value, json};
use std::path::{Path, PathBuf};

/// The team's client asks a person before it runs a destructive tool, so those tools aren't offered to a model unasked:
/// they aren't part of the surface the team reviews.
fn offered() -> Stage {
    Stage::new("offered", |results| {
        results.surface.tools.retain(|tool| tool["annotations"]["destructiveHint"] != true);
        Ok(())
    })
}

/// The team holds each definition to a budget of estimated tokens, and each declaration says whether it fits.
fn budget() -> Stage {
    Stage::new("budget", |results| {
        for entity in &mut results.entities {
            let estimate = entity["data"]["tokens"]["estimate"].as_u64().unwrap_or_default();
            entity["data"]["budget"] = json!(if estimate > 120 { "over" } else { "within" });
        }
        Ok(())
    })
}

/// The conventions on top of the built-in.
fn compose(options: &Options) -> Pipeline {
    defaults(options).after(STAGE_LIST, [offered()]).after(STAGE_ENTITIES, [budget()])
}

/// The fixture server's After revision.
fn server() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../mcp-server/tests/fixtures/notes/after")
        .canonicalize()
        .unwrap()
}

/// The extraction `pipeline` make of the fixture server, started as its configuration says, trusted or not.
fn collect_with(compose: impl FnOnce(&Options) -> Pipeline, trusted: bool) -> anyhow::Result<Value> {
    let definition = json!({"id": "notes", "extractor": "mcp-server",
        "inputs": {"configuration": {"file": ".vscode/mcp.json", "server": "notes"}}});
    let root = server();
    let cx = if trusted {
        testing::trusted(&root, definition)
    } else {
        testing::context(&root, definition)
    };
    let cx = cx.with_environment(testing::tool_environment());
    testing::extract(&cx, |cx| extract(cx, compose))
}

fn collect(compose: impl FnOnce(&Options) -> Pipeline) -> anyhow::Result<Value> {
    collect_with(compose, true)
}

fn by_id(extraction: &Value) -> Map<String, Value> {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entity| (entity["id"].as_str().unwrap().to_owned(), entity.clone()))
        .collect()
}

#[test]
fn a_teams_conventions_compose_on_the_built_in() {
    let built_in = collect(defaults).unwrap();
    let extended = collect(compose).unwrap();
    let (before, after) = (by_id(&built_in), by_id(&extended));

    // The destructive tool isn't offered, and each declaration says whether it fits the budget.
    assert!(before.contains_key("tool:delete_note") && !after.contains_key("tool:delete_note"));
    assert_eq!(after["tool:search_notes"]["data"]["budget"], "over");
    assert_eq!(after["resource:notes://index"]["data"]["budget"], "within");

    // Everything else is the built-in's, as it draws it, but for the budgets.
    assert_eq!(after.len(), before.len() - 1);
    for (id, entity) in &after {
        let mut drawn = entity.clone();
        drawn["data"].as_object_mut().unwrap().remove("budget").unwrap();
        assert_eq!(Some(&drawn), before.get(id), "{id}");
    }
    assert_eq!(extended["metadata"], built_in["metadata"]);
    assert_eq!(extended["presence"], built_in["presence"]);
}

#[test]
fn the_server_starts_only_when_trusted() {
    let error = format!("{:#}", collect_with(defaults, false).unwrap_err());
    assert!(error.contains("pass --trust"), "{error}");
}

#[test]
fn a_composition_naming_a_missing_stage_fails_naming_its_stages() {
    // Before any stage runs: untrusted, listing would fail first.
    let error = format!(
        "{:#}",
        collect_with(|options| defaults(options).after("tokens", [budget()]), false).unwrap_err()
    );
    assert!(
        error.contains("a stage after `tokens`") && error.contains("mcp-server/launch, mcp-server/list, mcp-server/entities"),
        "{error}"
    );
}
