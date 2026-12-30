//! The `github-agentic-workflows` built-in's Starlark scripts (**experimental**, decision 0100): the module a script
//! loads, `@projections/agentic`, over the graph the graph stage draws. With the `scripts` feature.
//!
//! The module exports `agentic`: the stage names (`agentic.GRAPH` is [`STAGE_GRAPH`], and so on), a factory for each
//! stage (`agentic.groups(groups = "prefix")`) and `agentic.defaults(options)`, the built-in's pipeline. A script's
//! stage goes after the graph stage and gets the shared graph context ([`GraphContext`]) over the workflows and their
//! groups: it reads them, sets values of its own, removes a workflow or group with every relationship to it, adds
//! entities and relationships, and reports warnings. What the workflows say stays as they say it.

use crate::pipeline::{
    Pipeline, STAGE_CAPABILITIES, STAGE_FILES, STAGE_GRAPH, STAGE_GROUPS, STAGE_LOCKS, STAGE_WORKFLOWS, Stage, capabilities_stage, files,
    graph, groups_stage, locks, workflows,
};
use crate::{Options, extract, options};
use anyhow::{Result, anyhow, bail};
use projections_extractor_sdk::Context;
use projections_extractor_starlark::{
    Binding, Composed, DrawnValues, GraphContext, GraphHost, GraphRules, Runtime, builtin_stage, compose, new_pipeline, to_json,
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
pub const SCRIPT_MODULE: &str = "@projections/agentic";

/// The major version of the script surface: the module's names, the context's methods and the stage names. It's `0`
/// while scripts are experimental, so any release may change it.
pub const SCRIPT_VERSION: u32 = 0;

/// What `github-agentic-workflows` offers scripts.
pub const BINDING: Binding = Binding {
    extractor: crate::EXTRACTOR,
    module: SCRIPT_MODULE,
    symbol: "agentic",
    version: SCRIPT_VERSION,
    members: agentic_module,
};

/// What the graph context says and keeps for `github-agentic-workflows`.
const RULES: GraphRules = GraphRules {
    noun: "workflow or group",
    drawn_by: STAGE_GRAPH,
    drawn_from: "the workflows",
    drawn_values: &[],
};

/// The extraction `script` composes, of the workflows the definition selects at the revision `cx` examines: as
/// [`extract`] gives it, with the pipeline the script's `pipeline(options, inputs)` returns, and the warnings its
/// stages reported.
pub fn collect_script(cx: &Context, script: &Script) -> Result<Json> {
    // A script is repository code: however the extractor is invoked, it runs only when the run is trusted.
    cx.require_trust()?;
    let definition = cx.definition();
    options(definition)?;
    let inputs = crate::options::script_inputs(definition);
    let (stages, runtime) = compose(script, &BINDING, &crate::options::script_options(definition), &inputs)?;
    let recorded = DrawnValues::default();
    // A stage before the graph stage has no entities to read or change: they're drawn there.
    let mut drawn = false;
    let mut made_stages = Vec::with_capacity(stages.len());
    for stage in stages {
        let draws = matches!(&stage, Composed::Builtin { name, .. } if name == STAGE_GRAPH);
        made_stages.push(made(stage, &runtime, drawn, &recorded)?);
        drawn |= draws;
    }
    let pipeline = Pipeline::from(made_stages);
    let extraction = extract(cx, |_| pipeline);
    for warning in runtime.take_warnings() {
        cx.warn(warning);
    }
    extraction
}

/// The stage `composed` names: one of the built-in's own, made by its factory, or the script's, run over the graph
/// context. `drawn` says whether the graph stage runs before it.
fn made(composed: Composed, runtime: &Rc<Runtime>, drawn: bool, recorded: &DrawnValues) -> Result<Stage> {
    match composed {
        Composed::Builtin { name, options } => builtin(&name, &options),
        Composed::Script { name, run } => {
            let (runtime, recorded) = (Rc::clone(runtime), recorded.clone());
            let stage = name.clone();
            Ok(Stage::new(&name, move |workflows| {
                if drawn {
                    recorded.record(&workflows.entities);
                }
                let mut host = GraphHost {
                    entities: &mut workflows.entities,
                    relationships: &mut workflows.relationships,
                    runtime: &runtime,
                    stage: &stage,
                    drawn,
                    rules: &RULES,
                    recorded: Some(&recorded),
                };
                runtime.run_stage(&stage, &run, GraphContext, &mut host)
            }))
        }
    }
}

/// The built-in's own stage `name`, made by its factory from `given`, its part of the options.
fn builtin(name: &str, given: &Json) -> Result<Stage> {
    let options: Options = crate::options::stage_options(given)?;
    Ok(match name {
        STAGE_FILES => files(options.paths, options.exclude),
        STAGE_WORKFLOWS => workflows(options.classes),
        STAGE_LOCKS => locks(),
        STAGE_CAPABILITIES => capabilities_stage(options.classes),
        STAGE_GROUPS => groups_stage(options.groups),
        STAGE_GRAPH => graph(),
        _ => bail!("github-agentic-workflows has no stage named {name}"),
    })
}

/// The built-in's stage `name` with `given`, its part of the options, checked as the inputs of the same names are, so
/// a factory given what the definition couldn't hold fails at the script's line.
fn checked<'v>(heap: Heap<'v>, name: &str, given: Json) -> anyhow::Result<Value<'v>> {
    crate::options::stage_options(&given).map_err(|error| anyhow!("{name}'s arguments: {error:#}"))?;
    Ok(builtin_stage(heap, name, given))
}

/// A value a factory is given, as JSON, or `None`.
fn given_json(value: NoneOr<Value>, name: &str) -> anyhow::Result<Json> {
    value.into_option().map_or(Ok(Json::Null), |value| to_json(value, name))
}

/// The members of `agentic`: the stage names, a factory for each stage, and `defaults`.
#[starlark_module]
fn agentic_module(builder: &mut GlobalsBuilder) {
    const FILES: &str = STAGE_FILES;
    const WORKFLOWS: &str = STAGE_WORKFLOWS;
    const LOCKS: &str = STAGE_LOCKS;
    const CAPABILITIES: &str = STAGE_CAPABILITIES;
    const GROUPS: &str = STAGE_GROUPS;
    const GRAPH: &str = STAGE_GRAPH;
    /// The major version of the script surface this CLI offers.
    const VERSION: i32 = SCRIPT_VERSION as i32;

    /// The built-in's pipeline: its stages in order, each given its part of `options`.
    fn defaults<'v>(options: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let options = to_json(options, "options")?;
        let stages = vec![
            checked(heap, STAGE_FILES, json!({"paths": options["paths"], "exclude": options["exclude"]}))?,
            checked(heap, STAGE_WORKFLOWS, json!({"classes": options["classes"]}))?,
            builtin_stage(heap, STAGE_LOCKS, json!({})),
            checked(heap, STAGE_CAPABILITIES, json!({"classes": options["classes"]}))?,
            checked(heap, STAGE_GROUPS, json!({"groups": options["groups"]}))?,
            builtin_stage(heap, STAGE_GRAPH, json!({})),
        ];
        Ok(new_pipeline(heap, stages))
    }

    /// The files stage: the workflow files `paths` selects (else the built-in's), but `exclude` leaves out.
    fn files<'v>(
        #[starlark(require = named, default = NoneOr::None)] paths: NoneOr<UnpackList<String>>,
        #[starlark(require = named, default = NoneOr::None)] exclude: NoneOr<UnpackList<String>>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        let given = json!({
            "paths": paths.into_option().map(|list| list.items),
            "exclude": exclude.into_option().map(|list| list.items),
        });
        checked(heap, STAGE_FILES, given)
    }

    /// The workflows stage: each workflow's front matter, its imports and skills classed by `classes` (a dict of class
    /// name to globs, as `inputs.classes`).
    fn workflows<'v>(
        #[starlark(require = named, default = NoneOr::None)] classes: NoneOr<Value<'v>>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        checked(heap, STAGE_WORKFLOWS, json!({"classes": given_json(classes, "classes")?}))
    }

    /// The locks stage: whether each workflow's compiled lock file matches it.
    fn locks<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_LOCKS, json!({})))
    }

    /// The capabilities stage: what each workflow can do, its imports and skills classed by `classes`.
    fn capabilities<'v>(
        #[starlark(require = named, default = NoneOr::None)] classes: NoneOr<Value<'v>>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        checked(heap, STAGE_CAPABILITIES, json!({"classes": given_json(classes, "classes")?}))
    }

    /// The groups stage: each workflow in the group `groups` gives it (`"prefix"`, or a dict of group name to globs,
    /// as `inputs.groups`).
    fn groups<'v>(
        #[starlark(require = named, default = NoneOr::None)] groups: NoneOr<Value<'v>>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        checked(heap, STAGE_GROUPS, json!({"groups": given_json(groups, "groups")?}))
    }

    /// The graph stage: each workflow and group, and what dispatches and contains what.
    fn graph<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_GRAPH, json!({})))
    }
}
