//! The `xcode-modules` built-in's Starlark scripts (**experimental**, decision 0210): the module a script loads,
//! `@projections/xcode`, over the graph the graph stage draws. With the `scripts` feature.
//!
//! The module exports `xcode`: the stage names (`xcode.GRAPH` is [`STAGE_GRAPH`], and so on), a factory for each stage
//! (`xcode.targets(configuration = "Release")`) and `xcode.defaults(options)`, the built-in's pipeline. A script's
//! stage goes after the graph stage and gets the shared graph context ([`GraphContext`](projections_extractor_starlark::GraphContext)) over the targets and the
//! packages they depend on: it reads them, sets values of its own, removes one with every relationship to it, adds
//! entities and relationships, and reports warnings. What the projects and pins say stays as they say it.

use crate::pipeline::{Pipeline, STAGE_GRAPH, STAGE_LIMITATIONS, STAGE_PINS, STAGE_PROJECTS, STAGE_TARGETS, Stage};
use crate::pipeline::{graph, limitations, pins, projects, targets};
use crate::{Options, extract, options};
use anyhow::{Result, anyhow, bail};
use projections_extractor_sdk::Context;
use projections_extractor_starlark::{
    Binding, Composed, DrawnValues, GraphHost, GraphRules, Runtime, builtin_stage, compose, new_pipeline, to_json,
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
pub const SCRIPT_MODULE: &str = "@projections/xcode";

/// The major version of the script surface: the module's names, the context's methods and the stage names. It's `0`
/// while scripts are experimental, so any release may change it.
pub const SCRIPT_VERSION: u32 = 0;

/// What `xcode-modules` offers scripts.
pub const BINDING: Binding = Binding {
    extractor: crate::EXTRACTOR,
    module: SCRIPT_MODULE,
    symbol: "xcode",
    version: SCRIPT_VERSION,
    members: xcode_module,
    declarations: Vec::new,
};

/// What the graph context says and keeps for `xcode-modules`.
const RULES: GraphRules = GraphRules {
    noun: "target or package",
    drawn_by: STAGE_GRAPH,
    drawn_from: "the projects and Package.resolved",
    // Every name the drawing stage may write on what it draws, including ones it writes only when the source has
    // them: a script never supplies one, even where the built-in drew none.
    drawn_values: &[
        "project",
        "type",
        "module",
        "sdk",
        "configuration",
        "imports",
        "source",
        "location",
        "requirement",
        "transitive",
        "version",
        "revision",
        "branch",
        "resolved",
    ],
    // And the relationships, `depends-on:` and `imports:`, which share the items' IDs.
    drawn_ids: &["xcode:", "swiftpm:", "depends-on:", "imports:"],
    drawn_kinds: &[],
    owns: &[],
};

/// The extraction `script` composes, of the Xcode projects the definition selects at the revision `cx` examines: as
/// [`extract`] gives it, with the pipeline the script's `pipeline(options, inputs)` returns, and the warnings its
/// stages reported.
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

/// The options a script's `pipeline` receives, as the built-in read them.
fn options_json(options: &Options) -> Json {
    json!({"projects": options.projects, "configuration": options.configuration, "imports": options.imports})
}

/// The stage `composed` names: one of the built-in's own, made by its factory, or the script's, run over the graph
/// context. `drawn` says whether the graph stage runs before it.
fn made(composed: Composed, runtime: &Rc<Runtime>, drawn: bool, recorded: &DrawnValues) -> Result<Stage> {
    match composed {
        Composed::Builtin { name, options } => builtin(&name, &options),
        Composed::Script { name, run, .. } => {
            let (runtime, recorded) = (Rc::clone(runtime), recorded.clone());
            let stage = name.clone();
            Ok(Stage::new(&name, move |xcode| {
                // A revision without a project is absent, so a stage after the graph has nothing to read or add to.
                if drawn && xcode.projects.is_empty() {
                    return Ok(());
                }
                if drawn {
                    recorded.record(&xcode.graph.entities);
                }
                let host = GraphHost {
                    entities: &mut xcode.graph.entities,
                    relationships: &mut xcode.graph.relationships,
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
    let options = crate::options::stage_options(given)?;
    Ok(match name {
        STAGE_PROJECTS => projects(options.projects),
        STAGE_TARGETS => targets(options.configuration, options.imports),
        STAGE_PINS => pins(),
        STAGE_GRAPH => graph(options.imports),
        STAGE_LIMITATIONS => limitations(options.imports),
        _ => bail!("xcode-modules has no stage named {name}"),
    })
}

/// The built-in's stage `name` with `given`, its part of the options, checked as the inputs of the same names are, so
/// a factory given what the definition couldn't hold fails at the script's line.
fn checked<'v>(heap: Heap<'v>, name: &str, given: Json) -> anyhow::Result<Value<'v>> {
    crate::options::stage_options(&given).map_err(|error| anyhow!("{name}'s arguments: {error:#}"))?;
    Ok(builtin_stage(heap, name, given))
}

/// The members of `xcode`: the stage names, a factory for each stage, and `defaults`.
#[starlark_module]
fn xcode_module(builder: &mut GlobalsBuilder) {
    const PROJECTS: &str = STAGE_PROJECTS;
    const TARGETS: &str = STAGE_TARGETS;
    const PINS: &str = STAGE_PINS;
    const GRAPH: &str = STAGE_GRAPH;
    const LIMITATIONS: &str = STAGE_LIMITATIONS;
    /// The major version of the script surface this CLI offers.
    const VERSION: i32 = SCRIPT_VERSION as i32;

    /// The built-in's pipeline: its stages in order, each given its part of `options`.
    fn defaults<'v>(options: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let options = to_json(options, "options")?;
        let stages = vec![
            checked(heap, STAGE_PROJECTS, json!({"projects": options["projects"]}))?,
            checked(
                heap,
                STAGE_TARGETS,
                json!({"configuration": options["configuration"], "imports": options["imports"]}),
            )?,
            builtin_stage(heap, STAGE_PINS, json!({})),
            checked(heap, STAGE_GRAPH, json!({"imports": options["imports"]}))?,
            checked(heap, STAGE_LIMITATIONS, json!({"imports": options["imports"]}))?,
        ];
        Ok(new_pipeline(heap, stages))
    }

    /// The projects stage: the `.xcodeproj` directories `paths` names that the revision has, else every one in it.
    fn projects<'v>(
        #[starlark(require = named, default = NoneOr::None)] paths: NoneOr<UnpackList<String>>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        checked(
            heap,
            STAGE_PROJECTS,
            json!({"projects": paths.into_option().map(|list| list.items)}),
        )
    }

    /// The targets stage: each target's module, with the settings of `configuration` (else its default), and, with
    /// `imports`, the modules its Swift sources import.
    fn targets<'v>(
        #[starlark(require = named, default = NoneOr::None)] configuration: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] imports: NoneOr<bool>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        let given = json!({"configuration": configuration.into_option(), "imports": imports.into_option()});
        checked(heap, STAGE_TARGETS, given)
    }

    /// The pins stage: what each project's `Package.resolved` pins.
    fn pins<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_PINS, json!({})))
    }

    /// The graph stage: each target and package, and what depends on and, with `imports`, imports what.
    fn graph<'v>(#[starlark(require = named, default = NoneOr::None)] imports: NoneOr<bool>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        checked(heap, STAGE_GRAPH, json!({"imports": imports.into_option()}))
    }

    /// The limitations stage: what the extraction couldn't read, with `imports` that imports are read from text.
    fn limitations<'v>(
        #[starlark(require = named, default = NoneOr::None)] imports: NoneOr<bool>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        checked(heap, STAGE_LIMITATIONS, json!({"imports": imports.into_option()}))
    }
}
