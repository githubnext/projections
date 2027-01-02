//! The `nuget-dependencies` built-in's Starlark scripts (**experimental**, decision 0210): the module a script loads,
//! `@projections/nuget`, over the graph the graph stage draws. With the `scripts` feature.
//!
//! The module exports `nuget`: the stage names (`nuget.GRAPH` is [`STAGE_GRAPH`], and so on), a factory for each
//! stage and `nuget.defaults(options)`, the built-in's pipeline. A script's stage goes after the graph stage and gets
//! the shared graph context ([`GraphContext`](projections_extractor_starlark::GraphContext)) over what the graph stage drew: it reads it, sets values of its own,
//! removes an entity with every relationship to it, adds entities and relationships, and reports warnings. What
//! the assets files says stays as it says it.

use crate::constants::{STAGE_ASSETS, STAGE_GRAPH, STAGE_LIMITATIONS};
use crate::pipeline::{Pipeline, Stage, assets, graph, limitations};
use crate::{Options, extract, options};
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
pub const SCRIPT_MODULE: &str = "@projections/nuget";

/// The major version of the script surface: the module's names, the context's methods and the stage names. It's `0`
/// while scripts are experimental, so any release may change it.
pub const SCRIPT_VERSION: u32 = 0;

/// What `nuget-dependencies` offers scripts.
pub const BINDING: Binding = Binding {
    extractor: crate::EXTRACTOR,
    module: SCRIPT_MODULE,
    symbol: "nuget",
    version: SCRIPT_VERSION,
    members: nuget_module,
    declarations: Vec::new,
};

/// What the graph context says and keeps for `nuget-dependencies`.
const RULES: GraphRules = GraphRules {
    noun: "project or package",
    drawn_by: STAGE_GRAPH,
    drawn_from: "the assets files",
    // Every name the drawing stage may write on what it draws, including ones it writes only when the source has
    // them: a script never supplies one, even where the built-in drew none.
    drawn_values: &["name", "path", "framework", "version", "target", "type"],
    drawn_ids: &["nuget-project:", "nuget-target:", "nuget-library:"],
    // A project's target frameworks, and the packages and project references each resolves, are its own: their IDs
    // include its path. A `references-project` edge reaches another project, which removal leaves.
    drawn_kinds: &[],
    owns: &[crate::constants::TARGETS, crate::constants::RESOLVED],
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
    match &options.assets {
        crate::Assets::Import(paths) => json!({"assetsPaths": paths}),
        crate::Assets::Restore { projects, dotnet } => json!({"projects": projects, "dotnet": dotnet}),
    }
}

/// The stage `composed` names: one of the built-in's own, made by its factory, or the script's, run over the graph
/// context. `drawn` says whether the graph stage runs before it.
fn made(composed: Composed, runtime: &Rc<Runtime>, drawn: bool, recorded: &DrawnValues, defined: &Options) -> Result<Stage> {
    match composed {
        Composed::Builtin { name, options } => builtin(&name, &options, defined),
        Composed::Script { name, run, .. } => {
            let (runtime, recorded) = (Rc::clone(runtime), recorded.clone());
            let stage = name.clone();
            Ok(Stage::new(&name, move |database| {
                // No assets file the definition names is at this revision: the extraction is absent, so a stage after the graph has nothing to read or add to.
                if drawn && database.projects.is_empty() {
                    return Ok(());
                }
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

/// The built-in's own stage `name`, made by its factory from `given`, its part of the options.
/// A stage that runs `dotnet restore` runs it only as `defined`, the definition's own options, say.
fn builtin(name: &str, given: &Json, defined: &Options) -> Result<Stage> {
    Ok(match name {
        STAGE_ASSETS => {
            let options = crate::options::stage_options(given)?;
            let runs = matches!(options.assets, crate::Assets::Restore { .. });
            runs_as_defined(STAGE_ASSETS, "dotnet restore", runs, options.assets == defined.assets)?;
            assets(options.assets)
        }
        STAGE_GRAPH => graph(),
        STAGE_LIMITATIONS => limitations(),
        _ => bail!("nuget-dependencies has no stage named {name}"),
    })
}

/// The built-in's stage `name` with `given`, its part of the options, checked as the inputs of the same names are, so
/// a factory given what the definition couldn't hold fails at the script's line.
fn checked<'v>(heap: Heap<'v>, name: &str, given: Json) -> anyhow::Result<Value<'v>> {
    crate::options::stage_options(&given).map_err(|error| anyhow!("{name}'s arguments: {error:#}"))?;
    Ok(builtin_stage(heap, name, given))
}

/// The members of `nuget`: the stage names, a factory for each stage, and `defaults`.
#[starlark_module]
fn nuget_module(builder: &mut GlobalsBuilder) {
    const ASSETS: &str = STAGE_ASSETS;
    const GRAPH: &str = STAGE_GRAPH;
    const LIMITATIONS: &str = STAGE_LIMITATIONS;
    /// The major version of the script surface this CLI offers.
    const VERSION: i32 = SCRIPT_VERSION as i32;

    /// The built-in's pipeline: its stages in order, each given its part of `options`.
    fn defaults<'v>(options: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let options = to_json(options, "options")?;
        let stages = vec![
            checked(
                heap,
                STAGE_ASSETS,
                json!({"assetsPaths": options["assetsPaths"], "projects": options["projects"], "dotnet": options["dotnet"]}),
            )?,
            builtin_stage(heap, STAGE_GRAPH, json!({})),
            builtin_stage(heap, STAGE_LIMITATIONS, json!({})),
        ];
        Ok(new_pipeline(heap, stages))
    }

    /// The assets stage: the `project.assets.json` files `paths` names, else each project restored with `dotnet` (every project file, or those `projects` names).
    fn assets<'v>(
        #[starlark(require = named, default = NoneOr::None)] paths: NoneOr<UnpackList<String>>,
        #[starlark(require = named, default = NoneOr::None)] projects: NoneOr<UnpackList<String>>,
        #[starlark(require = named, default = NoneOr::None)] dotnet: NoneOr<&str>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        checked(
            heap,
            STAGE_ASSETS,
            json!({"assetsPaths": paths.into_option().map(|list| list.items), "projects": projects.into_option().map(|list| list.items), "dotnet": dotnet.into_option()}),
        )
    }

    /// The graph stage: the projects, their target frameworks and what each resolves.
    fn graph<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_GRAPH, json!({})))
    }

    /// The limitations stage: how the assets were read, and each project the restore skipped.
    fn limitations<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_LIMITATIONS, json!({})))
    }
}
