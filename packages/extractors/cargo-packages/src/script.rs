//! The `cargo-dependencies` built-in's Starlark scripts (**experimental**, decision 0210): the module a script loads,
//! `@projections/cargo`, over the graph the graph stage draws. With the `scripts` feature.
//!
//! The module exports `cargo`: the stage names (`cargo.GRAPH` is [`STAGE_GRAPH`], and so on), a factory for each
//! stage and `cargo.defaults(options)`, the built-in's pipeline. A script's stage goes after the graph stage and gets
//! the shared graph context ([`GraphContext`](projections_extractor_starlark::GraphContext)) over what the graph stage drew: it reads it, sets values of its own,
//! removes an entity with every relationship to it, adds entities and relationships, and reports warnings. What the
//! metadata says stays as it says it.

use crate::constants::{STAGE_GRAPH, STAGE_METADATA, STAGE_PACKAGES};
use crate::pipeline::{Pipeline, Stage, graph, metadata, packages};
use crate::{Options, extract, options};
use anyhow::{Result, anyhow, bail};
use projections_extractor_sdk::Context;
use projections_extractor_starlark::{
    Binding, Composed, DrawnValues, GraphHost, GraphRules, Runtime, builtin_stage, compose, new_pipeline, runs_as_defined, to_json,
};
use serde_json::{Value as Json, json};
use starlark::environment::GlobalsBuilder;
use starlark::starlark_module;
use starlark::values::none::NoneOr;
use starlark::values::{Heap, Value};
use std::rc::Rc;

pub use projections_extractor_starlark::Script;

/// The module a script loads.
pub const SCRIPT_MODULE: &str = "@projections/cargo";

/// The major version of the script surface: the module's names, the context's methods and the stage names. It's `0`
/// while scripts are experimental, so any release may change it.
pub const SCRIPT_VERSION: u32 = 0;

/// What `cargo-dependencies` offers scripts.
pub const BINDING: Binding = Binding {
    extractor: crate::EXTRACTOR,
    module: SCRIPT_MODULE,
    symbol: "cargo",
    version: SCRIPT_VERSION,
    members: cargo_module,
    declarations: Vec::new,
};

/// What the graph context says and keeps for `cargo-dependencies`.
const RULES: GraphRules = GraphRules {
    noun: "package",
    drawn_by: STAGE_GRAPH,
    drawn_from: "the metadata",
    // Every name the drawing stage may write on what it draws, including ones it writes only when the source has
    // them: a script never supplies one, even where the built-in drew none.
    drawn_values: &["name", "version", "source", "workspaceMember"],
    drawn_ids: &["cargo:"],
    drawn_kinds: &[],
    owns: &[],
};

/// The extraction `script` composes at the revision `cx` examines: as [`extract`] gives it, with the pipeline the
/// script's `pipeline(options, inputs)` returns, and the warnings its stages reported.
pub fn collect_script(cx: &Context, script: &Script) -> Result<Json> {
    // A script is repository code: however the extractor is invoked, it runs only when the run is trusted.
    cx.require_trust()?;
    let definition = cx.definition();
    let options = options(definition)?;
    let inputs = crate::options::script_inputs(definition);
    let (stages, runtime) = compose(script, &BINDING, &options_json(&options), &inputs)?;
    let recorded = DrawnValues::default();
    // A stage before the graph stage has no entities to read or change: they're drawn there.
    let mut drawn = false;
    let mut made_stages = Vec::with_capacity(stages.len());
    for stage in stages {
        let is_graph = matches!(&stage, Composed::Builtin { name, .. } if name == STAGE_GRAPH);
        made_stages.push(made(stage, &runtime, drawn, &recorded, &options)?);
        drawn |= is_graph;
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
    match &options.metadata {
        crate::Metadata::Imported(path) => json!({"metadataPath": path}),
        crate::Metadata::Resolved { manifest, cargo } => json!({"manifestPath": manifest, "cargoPath": cargo}),
    }
}

/// The stage `composed` names: one of the built-in's own, made by its factory, or the script's, run over the graph
/// context. `drawn` says whether the graph stage runs before it; `defined` are the definition's own options.
fn made(composed: Composed, runtime: &Rc<Runtime>, drawn: bool, recorded: &DrawnValues, defined: &Options) -> Result<Stage> {
    match composed {
        Composed::Builtin { name, options } => builtin(&name, &options, defined),
        Composed::Script { name, run, .. } => {
            let (runtime, recorded) = (Rc::clone(runtime), recorded.clone());
            let stage = name.clone();
            Ok(Stage::new(&name, move |database| {
                if drawn {
                    recorded.record(&database.entities);
                }
                let host = GraphHost {
                    entities: &mut database.entities,
                    relationships: &mut database.relationships,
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

/// The built-in's own stage `name`, made by its factory from `given`, its part of the options: one that runs `cargo`
/// runs it only as `defined`, the definition's own options, say.
fn builtin(name: &str, given: &Json, defined: &Options) -> Result<Stage> {
    Ok(match name {
        STAGE_METADATA => {
            let options = crate::options::stage_options(given)?;
            let runs = matches!(options.metadata, crate::Metadata::Resolved { .. });
            runs_as_defined(STAGE_METADATA, "cargo metadata", runs, options.metadata == defined.metadata)?;
            metadata(options.metadata)
        }
        STAGE_PACKAGES => packages(),
        STAGE_GRAPH => graph(),
        _ => bail!("cargo-dependencies has no stage named {name}"),
    })
}

/// The first stage with `given`, its part of the options, checked as the inputs of the same names are, so a factory
/// given what the definition couldn't hold fails at the script's line.
fn first_stage<'v>(heap: Heap<'v>, given: Json) -> anyhow::Result<Value<'v>> {
    crate::options::stage_options(&given).map_err(|error| anyhow!("{}'s arguments: {error:#}", STAGE_METADATA))?;
    Ok(builtin_stage(heap, STAGE_METADATA, given))
}

/// The members of `cargo`: the stage names, a factory for each stage, and `defaults`.
#[starlark_module]
fn cargo_module(builder: &mut GlobalsBuilder) {
    const METADATA: &str = STAGE_METADATA;
    const PACKAGES: &str = STAGE_PACKAGES;
    const GRAPH: &str = STAGE_GRAPH;
    /// The major version of the script surface this CLI offers.
    const VERSION: i32 = SCRIPT_VERSION as i32;

    /// The built-in's pipeline: its stages in order, the first given its part of `options`.
    fn defaults<'v>(options: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let options = to_json(options, "options")?;
        let stages = vec![
            first_stage(
                heap,
                json!({"metadataPath": options["metadataPath"], "manifestPath": options["manifestPath"], "cargoPath": options["cargoPath"]}),
            )?,
            builtin_stage(heap, STAGE_PACKAGES, json!({})),
            builtin_stage(heap, STAGE_GRAPH, json!({})),
        ];
        Ok(new_pipeline(heap, stages))
    }

    /// The metadata stage: the `cargo metadata` output the file `path` holds, else Cargo's resolve of the manifest `manifest` (the root's `Cargo.toml` by default) with the Cargo executable `cargo`.
    fn metadata<'v>(
        #[starlark(require = named, default = NoneOr::None)] path: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] manifest: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] cargo: NoneOr<&str>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        first_stage(
            heap,
            json!({"metadataPath": path.into_option(), "manifestPath": manifest.into_option(), "cargoPath": cargo.into_option()}),
        )
    }

    /// The packages stage: the metadata's packages and what each depends on.
    fn packages<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_PACKAGES, json!({})))
    }

    /// The graph stage: each package and each dependency between two of them.
    fn graph<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_GRAPH, json!({})))
    }
}
