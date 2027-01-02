//! The `renderer-scenarios` built-in's Starlark scripts (**experimental**, decision 0210): the module a script loads,
//! `@projections/scenario-catalog`, over the documents and scenarios the entities stage draws. With the `scripts`
//! feature.
//!
//! The module exports `scenarios`: the stage names (`scenarios.ENTITIES` is [`STAGE_ENTITIES`], and so on), a factory
//! for each stage (`scenarios.files(exclude = ["drafts/**"])`) and `scenarios.defaults(options)`, the built-in's
//! pipeline. A script's stage goes after the entities stage and gets the shared graph context
//! ([`GraphContext`](projections_extractor_starlark::GraphContext)): it reads the documents and their scenarios; sets
//! values of its own; removes a scenario, or a document with its scenarios; adds entities and relationships; and
//! reports warnings. What the documents say (a scenario's renderer, group, extraction or comparison) stays as they say
//! it, and only the entities stage draws which document contains which scenario.

use crate::pipeline::{Pipeline, STAGE_DOCUMENTS, STAGE_ENTITIES, STAGE_FILES, Stage, documents, entities, files};
use crate::{Options, extract, options};
use anyhow::{Result, anyhow, bail};
use projections_extractor_sdk::Context;
use projections_extractor_starlark::{
    Binding, Composed, DrawnValues, GraphHost, GraphRules, Runtime, builtin_stage, compose, new_pipeline, to_json,
};
use serde_json::{Map, Value as Json, json};
use starlark::environment::GlobalsBuilder;
use starlark::starlark_module;
use starlark::values::none::NoneOr;
use starlark::values::{Heap, Value};
use std::rc::Rc;

pub use projections_extractor_starlark::Script;

/// The module a script loads.
pub const SCRIPT_MODULE: &str = "@projections/scenario-catalog";

/// The major version of the script surface: the module's names, the context's methods and the stage names. It's `0`
/// while scripts are experimental, so any release may change it.
pub const SCRIPT_VERSION: u32 = 0;

/// What `renderer-scenarios` offers scripts.
pub const BINDING: Binding = Binding {
    extractor: crate::EXTRACTOR,
    module: SCRIPT_MODULE,
    symbol: "scenarios",
    version: SCRIPT_VERSION,
    members: scenarios_module,
    declarations: Vec::new,
};

/// The inputs the files stage reads, which a script's `pipeline` receives as its options.
const OPTION_NAMES: [&str; 2] = ["include", "exclude"];

/// What the graph context says and keeps for `renderer-scenarios`.
const RULES: GraphRules = GraphRules {
    noun: "document or scenario",
    drawn_by: STAGE_ENTITIES,
    drawn_from: "the scenario documents",
    // What the documents say of each: never a script's to say, even on an entity of its own.
    drawn_values: &[
        "path",
        "renderer",
        "bundle",
        "scenarios",
        "group",
        "description",
        "presentation",
        "mode",
        "extraction",
        "before",
        "after",
        "review",
        "comparison",
        "comparator",
    ],
    drawn_ids: &["scenarios:", "scenario:"],
    // A document lists its scenarios, in its order: a script's `contains` would give a scenario a second document.
    drawn_kinds: &["contains"],
    owns: &[],
};

/// The extraction `script` composes at the revision `cx` examines: as [`extract`] gives it, with the pipeline the
/// script's `pipeline(options, inputs)` returns, and the warnings its stages reported.
pub fn collect_script(cx: &Context, script: &Script) -> Result<Json> {
    // A script is repository code: however the extractor is invoked, it runs only when the run is trusted.
    cx.require_trust()?;
    let definition = cx.definition();
    options(definition)?;
    let inputs = crate::options::script_inputs(definition);
    let (stages, runtime) = compose(script, &BINDING, &options_json(&inputs), &inputs)?;
    let recorded = DrawnValues::default();
    // A stage before the entities stage has no documents or scenarios to read or change: they're drawn there.
    let mut drawn = false;
    let mut made_stages = Vec::with_capacity(stages.len());
    for stage in stages {
        let is_drawing = matches!(&stage, Composed::Builtin { name, .. } if name == STAGE_ENTITIES);
        made_stages.push(made(stage, &runtime, drawn, &recorded)?);
        drawn |= is_drawing;
    }
    let pipeline = Pipeline::from(made_stages);
    let extraction = extract(cx, |_| pipeline);
    for warning in runtime.take_warnings() {
        cx.warn(warning);
    }
    extraction
}

/// The options a script's `pipeline` receives: the inputs the files stage reads, as the definition gives them.
fn options_json(inputs: &Json) -> Json {
    let given: Map<String, Json> = OPTION_NAMES
        .iter()
        .filter_map(|name| inputs.get(*name).map(|value| ((*name).to_owned(), value.clone())))
        .collect();
    Json::Object(given)
}

/// The stage `composed` names: one of the built-in's own, made by its factory, or the script's, run over the graph
/// context. `drawn` says whether the entities stage runs before it.
fn made(composed: Composed, runtime: &Rc<Runtime>, drawn: bool, recorded: &DrawnValues) -> Result<Stage> {
    match composed {
        Composed::Builtin { name, options } => builtin(&name, &options),
        Composed::Script { name, run, .. } => {
            let (runtime, recorded) = (Rc::clone(runtime), recorded.clone());
            let stage = name.clone();
            Ok(Stage::new(&name, move |catalog| {
                if drawn {
                    recorded.record(&catalog.entities);
                }
                let host = GraphHost {
                    entities: &mut catalog.entities,
                    relationships: &mut catalog.relationships,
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

/// The options `given` names, read and checked as the definition's inputs of the same names are, so a factory fails as
/// the definition would.
fn read(given: &Json) -> Result<Options> {
    Options::read(given)
}

/// The built-in's own stage `name`, made by its factory from `given`, its part of the options.
fn builtin(name: &str, given: &Json) -> Result<Stage> {
    Ok(match name {
        STAGE_FILES => files(read(given)?),
        STAGE_DOCUMENTS => documents(),
        STAGE_ENTITIES => entities(),
        _ => bail!("renderer-scenarios has no stage named {name}"),
    })
}

/// The built-in's stage `name` with `given`, its part of the options, checked as the inputs of the same names are, so
/// a factory given what the definition couldn't hold fails at the script's line.
fn checked<'v>(heap: Heap<'v>, name: &str, given: Json) -> anyhow::Result<Value<'v>> {
    read(&given).map_err(|error| anyhow!("{name}'s arguments: {error:#}"))?;
    Ok(builtin_stage(heap, name, given))
}

/// `given` without the options a script left `None`.
fn named(given: &[(&str, Option<Json>)]) -> Json {
    let given = given.iter().filter_map(|(name, value)| Some(((*name).to_owned(), value.clone()?)));
    Json::Object(given.collect())
}

/// The members of `scenarios`: the stage names, a factory for each stage, and `defaults`.
#[starlark_module]
fn scenarios_module(builder: &mut GlobalsBuilder) {
    const FILES: &str = STAGE_FILES;
    const DOCUMENTS: &str = STAGE_DOCUMENTS;
    const ENTITIES: &str = STAGE_ENTITIES;
    /// The major version of the script surface this CLI offers.
    const VERSION: i32 = SCRIPT_VERSION as i32;

    /// The built-in's pipeline: its stages in order, each given its part of `options`.
    fn defaults<'v>(options: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let options = options_json(&to_json(options, "options")?);
        let stages = vec![
            checked(
                heap,
                STAGE_FILES,
                named(&[
                    ("include", options.get("include").cloned()),
                    ("exclude", options.get("exclude").cloned()),
                ]),
            )?,
            builtin_stage(heap, STAGE_DOCUMENTS, json!({})),
            builtin_stage(heap, STAGE_ENTITIES, json!({})),
        ];
        Ok(new_pipeline(heap, stages))
    }

    /// The files stage: the revision's files `include` and `exclude` select, as the definition's inputs of the same
    /// names do (every `scenarios.json` by default).
    fn files<'v>(
        #[starlark(require = named, default = NoneOr::None)] include: NoneOr<Value<'v>>,
        #[starlark(require = named, default = NoneOr::None)] exclude: NoneOr<Value<'v>>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        let include = include.into_option().map(|value| to_json(value, "files's include")).transpose()?;
        let exclude = exclude.into_option().map(|value| to_json(value, "files's exclude")).transpose()?;
        checked(heap, STAGE_FILES, named(&[("include", include), ("exclude", exclude)]))
    }

    /// The documents stage: each document read, with its scenarios, their extractions and comparisons.
    fn documents<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_DOCUMENTS, json!({})))
    }

    /// The entities stage: each document, and the scenarios it lists.
    fn entities<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_ENTITIES, json!({})))
    }
}
