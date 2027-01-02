//! The `terraform-infrastructure` built-in's Starlark scripts (**experimental**, decision 0210): the module a script loads,
//! `@projections/plan`, over the graph the graph stage draws. With the `scripts` feature.
//!
//! The module exports `plan`: the stage names (`plan.GRAPH` is [`STAGE_GRAPH`], and so on), a factory for each
//! stage and `plan.defaults(options)`, the built-in's pipeline. A script's stage goes after the graph stage and gets
//! the shared graph context ([`GraphContext`](projections_extractor_starlark::GraphContext)) over what the graph stage drew: it reads it, sets values of its own,
//! removes an entity with every relationship to it, adds entities and relationships, and reports warnings. What
//! the plan says stays as it says it.

use crate::pipeline::{Pipeline, STAGE_GRAPH, STAGE_PLAN, Stage, graph_stage, plan_stage};
use crate::{Options, extract, options};
use anyhow::{Result, anyhow, bail};
use projections_extractor_sdk::Context;
use projections_extractor_starlark::{
    Binding, Composed, DrawnValues, GraphHost, GraphRules, Runtime, UNNAMESPACED, builtin_stage, compose, new_pipeline, runs_as_defined,
    to_json,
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
pub const SCRIPT_MODULE: &str = "@projections/plan";

/// The major version of the script surface: the module's names, the context's methods and the stage names. It's `0`
/// while scripts are experimental, so any release may change it.
pub const SCRIPT_VERSION: u32 = 0;

/// What `terraform-infrastructure` offers scripts.
pub const BINDING: Binding = Binding {
    extractor: crate::EXTRACTOR,
    module: SCRIPT_MODULE,
    symbol: "plan",
    version: SCRIPT_VERSION,
    members: plan_module,
    declarations: Vec::new,
};

/// What the graph context says and keeps for `terraform-infrastructure`.
const RULES: GraphRules = GraphRules {
    noun: "resource or module",
    drawn_by: STAGE_GRAPH,
    drawn_from: "the plan",
    // What the plan says about a resource or module, each of which it may leave out (no action for one it leaves
    // alone, no `importing` without an import): never a script's to say, even when no entity has it.
    drawn_values: &[
        "provider",
        "module",
        "action",
        "replaceOrder",
        "replaceReason",
        "replacePaths",
        "importing",
        "values",
        "source",
    ],
    // Addresses, which have no namespace of their own: a script's own IDs have one, so none is an address another
    // revision plans (one this plan destroys, say).
    drawn_ids: &[UNNAMESPACED],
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
    match &options.plan {
        crate::Plan::Json(path) => json!({"planJsonPath": path}),
        crate::Plan::Terraform {
            terraform,
            run: crate::Run::Saved(plan),
        } => json!({"terraformPath": terraform, "planPath": plan}),
        crate::Plan::Terraform {
            terraform,
            run: crate::Run::Planned { directory, arguments },
        } => {
            json!({"terraformPath": terraform, "directory": directory, "planArguments": arguments})
        }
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
/// A stage that runs `terraform` runs it only as `defined`, the definition's own options, say.
fn builtin(name: &str, given: &Json, defined: &Options) -> Result<Stage> {
    Ok(match name {
        STAGE_PLAN => {
            let options = crate::options::stage_options(given)?;
            let runs = matches!(options.plan, crate::Plan::Terraform { .. });
            runs_as_defined(STAGE_PLAN, "terraform", runs, options.plan == defined.plan)?;
            plan_stage(options.plan)
        }
        STAGE_GRAPH => graph_stage(),
        _ => bail!("terraform-infrastructure has no stage named {name}"),
    })
}

/// The built-in's stage `name` with `given`, its part of the options, checked as the inputs of the same names are, so
/// a factory given what the definition couldn't hold fails at the script's line.
fn checked<'v>(heap: Heap<'v>, name: &str, given: Json) -> anyhow::Result<Value<'v>> {
    crate::options::stage_options(&given).map_err(|error| anyhow!("{name}'s arguments: {error:#}"))?;
    Ok(builtin_stage(heap, name, given))
}

/// The members of `plan`: the stage names, a factory for each stage, and `defaults`.
#[starlark_module]
fn plan_module(builder: &mut GlobalsBuilder) {
    const PLAN: &str = STAGE_PLAN;
    const GRAPH: &str = STAGE_GRAPH;
    /// The major version of the script surface this CLI offers.
    const VERSION: i32 = SCRIPT_VERSION as i32;

    /// The built-in's pipeline: its stages in order, each given its part of `options`.
    fn defaults<'v>(options: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let options = to_json(options, "options")?;
        let stages = vec![
            checked(
                heap,
                STAGE_PLAN,
                json!({"planJsonPath": options["planJsonPath"], "planPath": options["planPath"], "terraformPath": options["terraformPath"], "directory": options["directory"], "planArguments": options["planArguments"]}),
            )?,
            builtin_stage(heap, STAGE_GRAPH, json!({})),
        ];
        Ok(new_pipeline(heap, stages))
    }

    /// The plan stage: the plan or state JSON `path` holds; else what Terraform (`terraform`, `terraform` on `PATH` by default) shows of the saved plan `saved`, or of a plan of `directory` (the root by default) with `arguments`.
    fn plan<'v>(
        #[starlark(require = named, default = NoneOr::None)] path: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] saved: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] terraform: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] directory: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] arguments: NoneOr<UnpackList<String>>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        checked(
            heap,
            STAGE_PLAN,
            json!({"planJsonPath": path.into_option(), "planPath": saved.into_option(), "terraformPath": terraform.into_option(), "directory": directory.into_option(), "planArguments": arguments.into_option().map(|list| list.items)}),
        )
    }

    /// The graph stage: the document's resources, modules and references.
    fn graph<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_GRAPH, json!({})))
    }
}
