//! The `bundler-dependencies` built-in's Starlark scripts (**experimental**, decision 0210): the module a script loads,
//! `@projections/bundler`, over the graph the graph stage draws. With the `scripts` feature.
//!
//! The module exports `bundler`: the stage names (`bundler.GRAPH` is [`STAGE_GRAPH`], and so on), a factory for each
//! stage (`bundler.files(lockfile = "gems.locked")`) and `bundler.defaults(options)`, the built-in's pipeline. A script's
//! stage goes after the graph stage and gets the shared graph context ([`GraphContext`](projections_extractor_starlark::GraphContext)) over the project and its gems:
//! it reads them, sets values of its own, removes a gem with every relationship to it, adds entities and relationships,
//! and reports warnings. What the lockfile says about a gem stays as the lockfile says it.

use crate::pipeline::{Pipeline, STAGE_FILES, STAGE_GRAPH, STAGE_READ, Stage, files, graph, read};
use crate::{Options, extract, options};
use anyhow::{Result, anyhow, bail};
use projections_extractor_sdk::Context;
use projections_extractor_starlark::{
    Binding, Composed, DrawnValues, GraphHost, GraphRules, Runtime, builtin_stage, compose, new_pipeline, to_json,
};
use serde_json::{Value as Json, json};
use starlark::environment::GlobalsBuilder;
use starlark::starlark_module;
use starlark::values::none::NoneOr;
use starlark::values::{Heap, Value};
use std::rc::Rc;

pub use projections_extractor_starlark::Script;

/// The module a script loads.
pub const SCRIPT_MODULE: &str = "@projections/bundler";

/// The major version of the script surface: the module's names, the context's methods and the stage names. It's `0`
/// while scripts are experimental, so any release may change it.
pub const SCRIPT_VERSION: u32 = 0;

/// What `bundler-dependencies` offers scripts.
pub const BINDING: Binding = Binding {
    extractor: crate::EXTRACTOR,
    module: SCRIPT_MODULE,
    symbol: "bundler",
    version: SCRIPT_VERSION,
    members: bundler_module,
    declarations: Vec::new,
};

/// What the graph context says and keeps for `bundler-dependencies`.
const RULES: GraphRules = GraphRules {
    noun: "project or gem",
    drawn_by: STAGE_GRAPH,
    drawn_from: "the lockfile",
    // Every name the drawing stage may write on what it draws, including ones it writes only when the source has
    // them: a script never supplies one, even where the built-in drew none.
    drawn_values: &[
        "path",
        "platforms",
        "ruby",
        "bundler",
        "gemspec",
        "name",
        "version",
        "source",
        "revision",
        "branch",
        "tag",
        "ref",
        "glob",
        "workspaceMember",
        "plugin",
    ],
    drawn_ids: &["package:", "project-root"],
    drawn_kinds: &[],
    owns: &[],
};

/// The extraction `script` composes, of the lockfile (or gemspec) the definition selects at the revision `cx`
/// examines: as [`extract`] gives it, with the pipeline the script's `pipeline(options, inputs)` returns, and the
/// warnings its stages reported.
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
        made_stages.push(made(stage, &runtime, drawn, &recorded)?);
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
    json!({"gemspec": options.gemspec, "lockfile": options.lockfile})
}

/// The stage `composed` names: one of the built-in's own, made by its factory, or the script's, run over the graph
/// context. `drawn` says whether the graph stage runs before it.
fn made(composed: Composed, runtime: &Rc<Runtime>, drawn: bool, recorded: &DrawnValues) -> Result<Stage> {
    match composed {
        Composed::Builtin { name, options } => builtin(&name, &options),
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

/// The built-in's own stage `name`, made by its factory from `given`, its part of the options.
fn builtin(name: &str, given: &Json) -> Result<Stage> {
    Ok(match name {
        STAGE_FILES => {
            let options = crate::options::stage_options(given)?;
            files(options.gemspec, options.lockfile)
        }
        STAGE_READ => read(),
        STAGE_GRAPH => graph(),
        _ => bail!("bundler-dependencies has no stage named {name}"),
    })
}

/// The files stage with `given`, its part of the options, checked as the inputs of the same names are, so a factory
/// given what the definition couldn't hold fails at the script's line.
fn files_stage<'v>(heap: Heap<'v>, given: Json) -> anyhow::Result<Value<'v>> {
    crate::options::stage_options(&given).map_err(|error| anyhow!("{STAGE_FILES}'s arguments: {error:#}"))?;
    Ok(builtin_stage(heap, STAGE_FILES, given))
}

/// The members of `bundler`: the stage names, a factory for each stage, and `defaults`.
#[starlark_module]
fn bundler_module(builder: &mut GlobalsBuilder) {
    const FILES: &str = STAGE_FILES;
    const READ: &str = STAGE_READ;
    const GRAPH: &str = STAGE_GRAPH;
    /// The major version of the script surface this CLI offers.
    const VERSION: i32 = SCRIPT_VERSION as i32;

    /// The built-in's pipeline: its stages in order, the files stage given `options`' `gemspec` and `lockfile`.
    fn defaults<'v>(options: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let options = to_json(options, "options")?;
        let stages = vec![
            files_stage(heap, json!({"gemspec": options["gemspec"], "lockfile": options["lockfile"]}))?,
            builtin_stage(heap, STAGE_READ, json!({})),
            builtin_stage(heap, STAGE_GRAPH, json!({})),
        ];
        Ok(new_pipeline(heap, stages))
    }

    /// The files stage: the lockfile `lockfile` names, else the one beside `gemspec` or at the root, or the gemspec of a
    /// gem that tracks none.
    fn files<'v>(
        #[starlark(require = named, default = NoneOr::None)] gemspec: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] lockfile: NoneOr<&str>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        files_stage(heap, json!({"gemspec": gemspec.into_option(), "lockfile": lockfile.into_option()}))
    }

    /// The read stage: the lockfile or gemspec the files stage chose.
    fn read<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_READ, json!({})))
    }

    /// The graph stage: the project, its gems and what depends on what.
    fn graph<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_GRAPH, json!({})))
    }
}
