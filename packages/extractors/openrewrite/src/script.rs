//! The `openrewrite-data-tables` built-in's Starlark scripts (**experimental**, decision 0210): the module a script
//! loads, `@projections/openrewrite`, over the graph the uses stage draws. With the `scripts` feature.
//!
//! The module exports `openrewrite`: the stage names (`openrewrite.USES` is [`STAGE_USES`], and so on), a factory for
//! each stage (`openrewrite.uses(detail = "type")`) and `openrewrite.defaults(options)`, the built-in's pipeline. A
//! script's stage goes after the uses stage and gets the shared graph context ([`GraphContext`](projections_extractor_starlark::GraphContext)): it reads the modules,
//! sources, packages and artifacts, and what uses and depends on what; sets values of its own; removes an entity with
//! what it contains and every relationship to them; adds entities and relationships; and reports warnings. What the
//! tables say stays as they say it.

use crate::pipeline::{Pipeline, STAGE_DEPENDENCIES, STAGE_TABLES, STAGE_USES, Stage, dependencies_stage, tables, uses_stage};
use crate::{Database, Detail, Options, extract, options};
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
pub const SCRIPT_MODULE: &str = "@projections/openrewrite";

/// The major version of the script surface: the module's names, the context's methods and the stage names. It's `0`
/// while scripts are experimental, so any release may change it.
pub const SCRIPT_VERSION: u32 = 0;

/// What `openrewrite-data-tables` offers scripts.
pub const BINDING: Binding = Binding {
    extractor: crate::EXTRACTOR,
    module: SCRIPT_MODULE,
    symbol: "openrewrite",
    version: SCRIPT_VERSION,
    members: openrewrite_module,
    declarations: Vec::new,
};

/// What the graph context says and keeps for `openrewrite-data-tables`.
const RULES: GraphRules = GraphRules {
    noun: "entity",
    drawn_by: STAGE_USES,
    drawn_from: "the data tables",
    // Every name the drawing stage may write on what it draws, including ones it writes only when the source has
    // them: a script never supplies one, even where the built-in drew none.
    drawn_values: &["sourceSet", "qualifiedName", "version", "versions"],
    // And the relationships, which share the items' IDs: an entity a script adds after the uses stage would take the ID
    // of one the dependencies stage draws.
    drawn_ids: &[
        "artifact:",
        "module:",
        "package:",
        "project:",
        "source:",
        "type:",
        "contains:",
        "depends-on:",
        "uses:",
    ],
    drawn_kinds: &[],
    owns: &[],
};

/// The extraction `script` composes, of the data tables the definition selects at the revision `cx` examines: as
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
    // A stage before the uses stage has nothing drawn to read or change.
    let mut drawn = false;
    let mut made_stages = Vec::with_capacity(stages.len());
    for stage in stages {
        let draws = matches!(&stage, Composed::Builtin { name, .. } if name == STAGE_USES);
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
    json!({
        "tables": options.tables,
        "detail": detail_name(options.detail),
        "packages": options.packages,
        "projects": options.projects,
        "root": options.root,
    })
}

/// `inputs.detail`'s name for `detail`.
fn detail_name(detail: Detail) -> &'static str {
    match detail {
        Detail::Package => "package",
        Detail::Type => "type",
    }
}

/// The stage `composed` names: one of the built-in's own, made by its factory, or the script's, run over the graph
/// context ([`run_script`]). `drawn` says whether the uses stage runs before it.
fn made(composed: Composed, runtime: &Rc<Runtime>, drawn: bool, recorded: &DrawnValues) -> Result<Stage> {
    match composed {
        Composed::Builtin { name, options } => builtin(&name, &options),
        Composed::Script { name, run, .. } => {
            let (runtime, recorded) = (Rc::clone(runtime), recorded.clone());
            let stage = name.clone();
            Ok(Stage::new(&name, move |database| {
                run_script(database, |entities, relationships| {
                    if drawn {
                        recorded.record(entities);
                    }
                    let host = GraphHost {
                        entities,
                        relationships,
                        runtime: &runtime,
                        stage: &stage,
                        drawn,
                        rules: &RULES,
                        recorded: Some(&recorded),
                        lookup: &projections_extractor_starlark::Lookup::default(),
                    };
                    host.run(&run)
                })
            }))
        }
    }
}

/// Runs `script` over the graph lent as lists, its entities and its relationships, then keys what the script leaves by
/// ID again.
fn run_script(database: &mut Database, script: impl FnOnce(&mut Vec<Json>, &mut Vec<Json>) -> Result<()>) -> Result<()> {
    let graph = &mut database.graph;
    let mut entities: Vec<Json> = std::mem::take(&mut graph.entities).into_values().collect();
    let mut relationships: Vec<Json> = std::mem::take(&mut graph.relationships).into_values().collect();
    let ran = script(&mut entities, &mut relationships);
    let id = |item: &Json| item["id"].as_str().unwrap_or_default().to_owned();
    graph.entities = entities.into_iter().map(|entity| (id(&entity), entity)).collect();
    graph.relationships = relationships.into_iter().map(|edge| (id(&edge), edge)).collect();
    ran
}

/// The built-in's own stage `name`, made by its factory from `given`, its part of the options.
fn builtin(name: &str, given: &Json) -> Result<Stage> {
    let options = crate::options::stage_options(given)?;
    Ok(match name {
        STAGE_TABLES => tables(options.tables, options.root),
        STAGE_USES => uses_stage(options.detail, options.packages, options.root),
        STAGE_DEPENDENCIES => dependencies_stage(options.projects),
        _ => bail!("openrewrite-data-tables has no stage named {name}"),
    })
}

/// The built-in's stage `name` with `given`, its part of the options, checked as the inputs of the same names are, so
/// a factory given what the definition couldn't hold fails at the script's line.
fn checked<'v>(heap: Heap<'v>, name: &str, given: Json) -> anyhow::Result<Value<'v>> {
    crate::options::stage_options(&given).map_err(|error| anyhow!("{name}'s arguments: {error:#}"))?;
    Ok(builtin_stage(heap, name, given))
}

/// The members of `openrewrite`: the stage names, a factory for each stage, and `defaults`.
#[starlark_module]
fn openrewrite_module(builder: &mut GlobalsBuilder) {
    const TABLES: &str = STAGE_TABLES;
    const USES: &str = STAGE_USES;
    const DEPENDENCIES: &str = STAGE_DEPENDENCIES;
    /// The major version of the script surface this CLI offers.
    const VERSION: i32 = SCRIPT_VERSION as i32;

    /// The built-in's pipeline: its stages in order, each given its part of `options`.
    fn defaults<'v>(options: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let options = to_json(options, "options")?;
        let stages = vec![
            checked(heap, STAGE_TABLES, json!({"tables": options["tables"], "root": options["root"]}))?,
            checked(
                heap,
                STAGE_USES,
                json!({"detail": options["detail"], "packages": options["packages"], "root": options["root"]}),
            )?,
            checked(heap, STAGE_DEPENDENCIES, json!({"projects": options["projects"]}))?,
        ];
        Ok(new_pipeline(heap, stages))
    }

    /// The tables stage: the data tables in the directories and `.csv` files `paths` names (else those it finds), their
    /// source paths read from `root`.
    fn tables<'v>(
        #[starlark(require = named, default = NoneOr::None)] paths: NoneOr<UnpackList<String>>,
        #[starlark(require = named, default = NoneOr::None)] root: NoneOr<&str>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        let given = json!({"tables": paths.into_option().map(|list| list.items), "root": root.into_option()});
        checked(heap, STAGE_TABLES, given)
    }

    /// The uses stage: each source file's uses of packages (`detail = "package"`) or types (`"type"`), inside its
    /// build module, for the packages the prefixes `packages` keep (every one when empty).
    fn uses<'v>(
        #[starlark(require = named, default = NoneOr::None)] detail: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] packages: NoneOr<UnpackList<String>>,
        #[starlark(require = named, default = NoneOr::None)] root: NoneOr<&str>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        let given = json!({
            "detail": detail.into_option(),
            "packages": packages.into_option().map(|list| list.items),
            "root": root.into_option(),
        });
        checked(heap, STAGE_USES, given)
    }

    /// The dependencies stage: each build project's dependencies, inside its module, or the one `projects` (a dict of
    /// project name to module directory) maps its name to.
    fn dependencies<'v>(
        #[starlark(require = named, default = NoneOr::None)] projects: NoneOr<Value<'v>>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        let projects = projects.into_option().map_or(Ok(Json::Null), |value| to_json(value, "projects"))?;
        checked(heap, STAGE_DEPENDENCIES, json!({"projects": projects}))
    }
}
