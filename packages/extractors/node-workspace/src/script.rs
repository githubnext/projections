//! The `workspace-dependencies` built-in's Starlark scripts (**experimental**, decision 0210): the module a script loads,
//! `@projections/workspace`, over the graph the graph stage draws. With the `scripts` feature.
//!
//! The module exports `workspace`: the stage names (`workspace.GRAPH` is [`STAGE_GRAPH`], and so on), a factory for each
//! stage and `workspace.defaults(options)`, the built-in's pipeline. A script's stage goes after the graph stage and gets
//! the shared graph context ([`GraphContext`](projections_extractor_starlark::GraphContext)) over what the graph stage drew: it reads it, sets values of its own,
//! removes an entity with every relationship to it, adds entities and relationships, and reports warnings. What
//! the lockfile says stays as it says it.

use crate::pipeline::{Pipeline, STAGE_GRAPH, STAGE_LOCKFILE, STAGE_WORKSPACE, Stage, graph, lockfile, workspace};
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
pub const SCRIPT_MODULE: &str = "@projections/workspace";

/// The major version of the script surface: the module's names, the context's methods and the stage names. It's `0`
/// while scripts are experimental, so any release may change it.
pub const SCRIPT_VERSION: u32 = 0;

/// What `workspace-dependencies` offers scripts.
pub const BINDING: Binding = Binding {
    extractor: crate::EXTRACTOR,
    module: SCRIPT_MODULE,
    symbol: "workspace",
    version: SCRIPT_VERSION,
    members: workspace_module,
    declarations: Vec::new,
};

/// What the graph context says and keeps for `workspace-dependencies`.
const RULES: GraphRules = GraphRules {
    noun: "package",
    drawn_by: STAGE_GRAPH,
    drawn_from: "the lockfile",
    // Every name the drawing stage may write on what it draws, including ones it writes only when the source has
    // them: a script never supplies one, even where the built-in drew none.
    drawn_values: &["workspaceMember", "path", "name", "version", "source", "sources", "integrity"],
    drawn_ids: &["package:", "workspace:", "workspace-root"],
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
    json!({"root": options.root, "packageManager": options.package_manager})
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
                // The workspace is absent at this revision: the extraction is absent, so a stage after the graph has nothing to read or add to.
                if drawn && database.absent {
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
fn builtin(name: &str, given: &Json) -> Result<Stage> {
    Ok(match name {
        STAGE_WORKSPACE => {
            let options = crate::options::stage_options(given)?;
            workspace(options.root, options.package_manager)
        }
        STAGE_LOCKFILE => lockfile(),
        STAGE_GRAPH => graph(),
        _ => bail!("workspace-dependencies has no stage named {name}"),
    })
}

/// The built-in's stage `name` with `given`, its part of the options, checked as the inputs of the same names are, so
/// a factory given what the definition couldn't hold fails at the script's line.
fn checked<'v>(heap: Heap<'v>, name: &str, given: Json) -> anyhow::Result<Value<'v>> {
    crate::options::stage_options(&given).map_err(|error| anyhow!("{name}'s arguments: {error:#}"))?;
    Ok(builtin_stage(heap, name, given))
}

/// The members of `workspace`: the stage names, a factory for each stage, and `defaults`.
#[starlark_module]
fn workspace_module(builder: &mut GlobalsBuilder) {
    const WORKSPACE: &str = STAGE_WORKSPACE;
    const LOCKFILE: &str = STAGE_LOCKFILE;
    const GRAPH: &str = STAGE_GRAPH;
    /// The major version of the script surface this CLI offers.
    const VERSION: i32 = SCRIPT_VERSION as i32;

    /// The built-in's pipeline: its stages in order, each given its part of `options`.
    fn defaults<'v>(options: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let options = to_json(options, "options")?;
        let stages = vec![
            checked(
                heap,
                STAGE_WORKSPACE,
                json!({"root": options["root"], "packageManager": options["packageManager"]}),
            )?,
            builtin_stage(heap, STAGE_LOCKFILE, json!({})),
            builtin_stage(heap, STAGE_GRAPH, json!({})),
        ];
        Ok(new_pipeline(heap, stages))
    }

    /// The workspace stage: the workspace in `root` (the repository's root by default) and its package manager, the one `package_manager` names (`npm`, `pnpm`, `yarn` or `bun`) or the one it declares or its lockfile shows.
    fn workspace<'v>(
        #[starlark(require = named, default = NoneOr::None)] root: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] package_manager: NoneOr<&str>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        checked(
            heap,
            STAGE_WORKSPACE,
            json!({"root": root.into_option(), "packageManager": package_manager.into_option()}),
        )
    }

    /// The lockfile stage: the lockfile the package manager reads.
    fn lockfile<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_LOCKFILE, json!({})))
    }

    /// The graph stage: the packages, what each declares and what the lockfile installs.
    fn graph<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_GRAPH, json!({})))
    }
}
