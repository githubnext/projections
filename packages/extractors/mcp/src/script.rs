//! The `mcp-server` built-in's Starlark scripts (**experimental**, decision 0210): the module a script loads,
//! `@projections/mcp`, over the declarations the entities stage draws. With the `scripts` feature.
//!
//! The module exports `mcp`: the stage names (`mcp.ENTITIES` is [`STAGE_ENTITIES`], and so on), a factory for each
//! stage and `mcp.defaults(options)`, the built-in's pipeline. A script's stage goes after the entities stage and gets
//! the shared graph context ([`GraphContext`](projections_extractor_starlark::GraphContext)) over the server's tools, prompts and resources: it reads them, sets
//! values of its own, removes one, adds entities and relationships, and reports warnings. What the server lists stays
//! as it lists it, and the server starts only as the definition says.

use crate::pipeline::{Pipeline, STAGE_ENTITIES, STAGE_LAUNCH, STAGE_LIST, Stage, entities, launch, list_stage};
use crate::{Options, Server, extract, options};
use anyhow::{Result, anyhow, bail};
use projections_extractor_sdk::Context;
use projections_extractor_starlark::{
    Binding, Composed, DrawnValues, GraphHost, GraphRules, Runtime, builtin_stage, compose, new_pipeline, runs_as_defined, to_json,
};
use serde_json::{Value as Json, json};
use starlark::environment::GlobalsBuilder;
use starlark::starlark_module;
use starlark::values::list::UnpackList;
use starlark::values::none::NoneOr;
use starlark::values::{Heap, Value};
use std::rc::Rc;

pub use projections_extractor_starlark::Script;

/// The module a script loads.
pub const SCRIPT_MODULE: &str = "@projections/mcp";

/// The major version of the script surface: the module's names, the context's methods and the stage names. It's `0`
/// while scripts are experimental, so any release may change it.
pub const SCRIPT_VERSION: u32 = 0;

/// What `mcp-server` offers scripts.
pub const BINDING: Binding = Binding {
    extractor: crate::EXTRACTOR,
    module: SCRIPT_MODULE,
    symbol: "mcp",
    version: SCRIPT_VERSION,
    members: mcp_module,
    declarations: Vec::new,
};

/// What the graph context says and keeps for `mcp-server`.
const RULES: GraphRules = GraphRules {
    noun: "declaration",
    drawn_by: STAGE_ENTITIES,
    drawn_from: "what the server lists",
    // What a declaration may list, which the server leaves out when it has none (a tool without an output schema): a
    // script never supplies it, even when no declaration has it.
    drawn_values: &[
        "description",
        "inputSchema",
        "outputSchema",
        "annotations",
        "title",
        "arguments",
        "uri",
        "uriTemplate",
        "name",
        "mimeType",
        "size",
    ],
    drawn_ids: &["tool:", "prompt:", "resource:", "resource-template:"],
    drawn_kinds: &[],
    owns: &[],
};

/// The extraction `script` composes, of the server the definition names at the revision `cx` examines: as [`extract`]
/// gives it, with the pipeline the script's `pipeline(options, inputs)` returns, and the warnings its stages reported.
pub fn collect_script(cx: &Context, script: &Script) -> Result<Json> {
    // A script is repository code: however the extractor is invoked, it runs only when the run is trusted.
    cx.require_trust()?;
    let definition = cx.definition();
    let options = options(definition)?;
    let inputs = crate::options::script_inputs(definition);
    let (stages, runtime) = compose(script, &BINDING, &options_json(&options), &inputs)?;
    let recorded = DrawnValues::default();
    // A stage before the entities stage has no declarations to read or change: they're drawn there.
    let mut drawn = false;
    let mut made_stages = Vec::with_capacity(stages.len());
    for stage in stages {
        let draws = matches!(&stage, Composed::Builtin { name, .. } if name == STAGE_ENTITIES);
        made_stages.push(made(stage, &runtime, drawn, &recorded, &options)?);
        drawn |= draws;
    }
    let pipeline = Pipeline::from(made_stages);
    let extraction = extract(cx, |_| pipeline);
    for warning in runtime.take_warnings() {
        cx.warn(warning);
    }
    extraction
}

/// The options a script's `pipeline` receives, as the built-in read them.
fn options_json(options: &Options) -> Json {
    match &options.server {
        Some(Server::Command { argv, directory }) => json!({"command": argv, "directory": directory}),
        Some(Server::Configuration { file, server }) => json!({"configuration": {"file": file, "server": server}}),
        None => json!({}),
    }
}

/// The stage `composed` names: one of the built-in's own, made by its factory, or the script's, run over the graph
/// context. `drawn` says whether the entities stage runs before it; `defined` are the definition's own options.
fn made(composed: Composed, runtime: &Rc<Runtime>, drawn: bool, recorded: &DrawnValues, defined: &Options) -> Result<Stage> {
    match composed {
        Composed::Builtin { name, options } => builtin(&name, &options, defined),
        Composed::Script { name, run, .. } => {
            let (runtime, recorded) = (Rc::clone(runtime), recorded.clone());
            let stage = name.clone();
            Ok(Stage::new(&name, move |results| {
                if drawn {
                    recorded.record(&results.entities);
                }
                let host = GraphHost {
                    entities: &mut results.entities,
                    relationships: &mut results.relationships,
                    runtime: &runtime,
                    stage: &stage,
                    drawn,
                    rules: &RULES,
                    recorded: Some(&recorded),
                    lookup: &projections_extractor_starlark::Lookup::default(),
                };
                host.run(&run)
            }))
        }
    }
}

/// The built-in's own stage `name`, made by its factory from `given`, its part of the options: the launch stage starts
/// the server only as `defined`, the definition's own options, say.
fn builtin(name: &str, given: &Json, defined: &Options) -> Result<Stage> {
    Ok(match name {
        STAGE_LAUNCH => {
            let options = crate::options::stage_options(given)?;
            runs_as_defined(
                STAGE_LAUNCH,
                "the server",
                options.server.is_some(),
                options.server == defined.server,
            )?;
            launch(options.server)
        }
        STAGE_LIST => list_stage(),
        STAGE_ENTITIES => entities(),
        _ => bail!("mcp-server has no stage named {name}"),
    })
}

/// The launch stage with `given`, checked as the inputs of the same names are, so a factory given what the definition
/// couldn't hold fails at the script's line.
fn launch_stage<'v>(heap: Heap<'v>, given: Json) -> anyhow::Result<Value<'v>> {
    crate::options::stage_options(&given).map_err(|error| anyhow!("{STAGE_LAUNCH}'s arguments: {error:#}"))?;
    Ok(builtin_stage(heap, STAGE_LAUNCH, given))
}

/// The members of `mcp`: the stage names, a factory for each stage, and `defaults`.
#[starlark_module]
fn mcp_module(builder: &mut GlobalsBuilder) {
    const LAUNCH: &str = STAGE_LAUNCH;
    const LIST: &str = STAGE_LIST;
    const ENTITIES: &str = STAGE_ENTITIES;
    /// The major version of the script surface this CLI offers.
    const VERSION: i32 = SCRIPT_VERSION as i32;

    /// The built-in's pipeline: its stages in order, the launch stage given `options`.
    fn defaults<'v>(options: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let options = to_json(options, "options")?;
        let stages = vec![
            launch_stage(heap, options)?,
            builtin_stage(heap, STAGE_LIST, json!({})),
            builtin_stage(heap, STAGE_ENTITIES, json!({})),
        ];
        Ok(new_pipeline(heap, stages))
    }

    /// The launch stage: the server the argv `command` starts (in `directory`), or the one named `server` in the MCP
    /// client configuration `file`. It starts only as the definition's own inputs say.
    fn launch<'v>(
        #[starlark(require = named, default = NoneOr::None)] command: NoneOr<UnpackList<String>>,
        #[starlark(require = named, default = NoneOr::None)] directory: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] file: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] server: NoneOr<&str>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        let configuration = match (file.into_option(), server.into_option()) {
            (None, None) => Json::Null,
            (file, server) => json!({"file": file, "server": server}),
        };
        let given = json!({
            "command": command.into_option().map(|list| list.items),
            "directory": directory.into_option(),
            "configuration": configuration,
        });
        launch_stage(heap, given)
    }

    /// The list stage: starts the server, lists its tools, prompts and resources, and stops it.
    fn list<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_LIST, json!({})))
    }

    /// The entities stage: each tool, prompt, resource and resource template the server listed.
    fn entities<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_ENTITIES, json!({})))
    }
}
