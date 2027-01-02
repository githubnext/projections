//! The `scip-file-references` built-in's Starlark scripts (**experimental**, decision 0210): the module a script loads,
//! `@projections/scip`, over the graph the graph stage draws. With the `scripts` feature.
//!
//! The module exports `scip`: the stage names (`scip.GRAPH` is [`STAGE_GRAPH`], and so on), a factory for each stage
//! (`scip.index(index = "index.scip")`) and `scip.defaults(options)`, the built-in's pipeline. A script's stage goes
//! after the graph stage and gets the shared graph context ([`GraphContext`](projections_extractor_starlark::GraphContext)): it reads the files and which refers to
//! which; sets values of its own; removes a file with every relationship to it; adds entities and relationships; and
//! reports warnings. What the index says stays as it says it. A script's index stage runs the indexer only as the
//! definition's inputs say.

use crate::pipeline::{
    GUARANTEE_DEFINITIONS_FOUND, GUARANTEE_DOCUMENTS_READ, GUARANTEE_GRAPH_DRAWN, GUARANTEE_INDEX_READ, GUARANTEE_REFERENCES_FOUND,
    Pipeline, STAGE_DEFINITIONS, STAGE_DOCUMENTS, STAGE_GRAPH, STAGE_INDEX, STAGE_REFERENCES, Stage, defaults, definitions, documents,
    graph, guarantees, index, references,
};
use crate::{Options, Source, extract, options};
use anyhow::{Result, anyhow, bail};
use projections_extractor_sdk::Context;
use projections_extractor_starlark::{
    Binding, Composed, Declared, DrawnValues, GraphHost, GraphRules, Runtime, builtin_stage, compose, declared_by, export_guarantees,
    make_stages, new_pipeline, runs_as_defined, to_json,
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
pub const SCRIPT_MODULE: &str = "@projections/scip";

/// The major version of the script surface: the module's names, the context's methods and the stage names. It's `0`
/// while scripts are experimental, so any release may change it.
pub const SCRIPT_VERSION: u32 = 0;

/// What `scip-file-references` offers scripts.
pub const BINDING: Binding = Binding {
    extractor: crate::EXTRACTOR,
    module: SCRIPT_MODULE,
    symbol: "scip",
    version: SCRIPT_VERSION,
    members,
    declarations,
};

/// The members of `scip`: the module's, and the guarantees its stages give.
fn members(builder: &mut GlobalsBuilder) {
    scip_module(builder);
    export_guarantees(
        builder,
        &[
            ("INDEX_READ", GUARANTEE_INDEX_READ),
            ("DOCUMENTS_READ", GUARANTEE_DOCUMENTS_READ),
            ("DEFINITIONS_FOUND", GUARANTEE_DEFINITIONS_FOUND),
            ("REFERENCES_FOUND", GUARANTEE_REFERENCES_FOUND),
            ("GRAPH_DRAWN", GUARANTEE_GRAPH_DRAWN),
        ],
    );
}

/// What the built-in's stages give and need.
fn declarations() -> Vec<Declared> {
    declared_by(&defaults(&Options::default()))
}

/// What the graph context says and keeps for `scip-file-references`.
const RULES: GraphRules = GraphRules {
    noun: "file",
    drawn_by: STAGE_GRAPH,
    drawn_from: "the index",
    // What the index says of a reference between two files: never a script's to say, even on a relationship of its own.
    drawn_values: &["references", "symbolCount", "symbols"],
    drawn_ids: &["file:", "references:"],
    // A reference's ID names two files by their paths, not their IDs: a script's, even between files the index
    // draws, could name another revision's reference between different ones.
    drawn_kinds: &["references"],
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
    // A stage before one that gives the drawn graph has no files to read or change.
    let made_stages = make_stages(stages, &runtime, &guarantees(), |stage, given| {
        made(stage, &runtime, given.has(GUARANTEE_GRAPH_DRAWN), &recorded, &options)
    })?;
    let pipeline = Pipeline::from(made_stages);
    let extraction = extract(cx, |_| pipeline);
    for warning in runtime.take_warnings() {
        cx.warn(warning);
    }
    extraction
}

/// The options a script's `pipeline` receives, as the built-in read them.
fn options_json(options: &Options) -> Json {
    let mut given = json!({"root": options.root});
    match &options.source {
        Some(Source::Index(path)) => given["index"] = json!(path),
        Some(Source::Indexer(argv)) => given["indexer"] = json!(argv),
        None => {}
    }
    given
}

/// The stage `composed` names: one of the built-in's own, made by its factory, or the script's, run over the graph
/// context. `drawn` says whether a stage before it gave the drawn graph.
fn made(composed: Composed, runtime: &Rc<Runtime>, drawn: bool, recorded: &DrawnValues, defined: &Options) -> Result<Stage> {
    match composed {
        Composed::Builtin { name, options } => builtin(&name, &options, defined),
        Composed::Script { name, run, .. } => {
            let (runtime, recorded) = (Rc::clone(runtime), recorded.clone());
            let stage = name.clone();
            Ok(Stage::new(&name, move |database| {
                // No index the definition names is at this revision: the extraction is absent, so a stage after the
                // graph has nothing to read or add to.
                if drawn && !database.present {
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

/// The built-in's own stage `name`, made by its factory from `given`, its part of the options. An index stage that
/// runs the indexer runs it only as `defined`, the definition's own options, say: the same argv, in the same root.
fn builtin(name: &str, given: &Json, defined: &Options) -> Result<Stage> {
    Ok(match name {
        STAGE_INDEX => {
            let options = crate::options::stage_options(given)?;
            let runs = matches!(options.source, Some(Source::Indexer(_)));
            let as_defined = options.source == defined.source && options.root == defined.root;
            runs_as_defined(STAGE_INDEX, "the SCIP indexer", runs, as_defined)?;
            index(options.root, options.source)
        }
        STAGE_DOCUMENTS => documents(root(given)?),
        STAGE_DEFINITIONS => definitions(),
        STAGE_REFERENCES => references(),
        STAGE_GRAPH => graph(),
        _ => bail!("scip-file-references has no stage named {name}"),
    })
}

/// The root `given` names, checked as `inputs.root` is: the repository's root without one.
fn root(given: &Json) -> Result<String> {
    let root = given["root"].as_str().unwrap_or(".").to_owned();
    crate::options::index_root(&root)?;
    Ok(root)
}

/// The built-in's stage `name` with `given`, its part of the options, checked as the inputs of the same names are, so
/// a factory given what the definition couldn't hold fails at the script's line.
fn checked<'v>(heap: Heap<'v>, name: &str, given: Json) -> anyhow::Result<Value<'v>> {
    let checked = match name {
        STAGE_INDEX => crate::options::stage_options(&given).map(|_| ()),
        _ => root(&given).map(|_| ()),
    };
    checked.map_err(|error| anyhow!("{name}'s arguments: {error:#}"))?;
    Ok(builtin_stage(heap, name, given))
}

/// The members of `scip`: the stage names, a factory for each stage, and `defaults`.
#[starlark_module]
fn scip_module(builder: &mut GlobalsBuilder) {
    const INDEX: &str = STAGE_INDEX;
    const DOCUMENTS: &str = STAGE_DOCUMENTS;
    const DEFINITIONS: &str = STAGE_DEFINITIONS;
    const REFERENCES: &str = STAGE_REFERENCES;
    const GRAPH: &str = STAGE_GRAPH;
    /// The major version of the script surface this CLI offers.
    const VERSION: i32 = SCRIPT_VERSION as i32;

    /// The built-in's pipeline: its stages in order, each given its part of `options`.
    fn defaults<'v>(options: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let options = to_json(options, "options")?;
        let stages = vec![
            checked(
                heap,
                STAGE_INDEX,
                json!({"root": options["root"], "index": options["index"], "indexer": options["indexer"]}),
            )?,
            checked(heap, STAGE_DOCUMENTS, json!({"root": options["root"]}))?,
            builtin_stage(heap, STAGE_DEFINITIONS, json!({})),
            builtin_stage(heap, STAGE_REFERENCES, json!({})),
            builtin_stage(heap, STAGE_GRAPH, json!({})),
        ];
        Ok(new_pipeline(heap, stages))
    }

    /// The index stage: the SCIP index `index` names, or the one `indexer` (an argv, run with trust, only as the
    /// definition's `inputs.indexer` is) writes, in `root` (the repository's root by default).
    fn index<'v>(
        #[starlark(require = named, default = NoneOr::None)] index: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] indexer: NoneOr<UnpackList<String>>,
        #[starlark(require = named, default = NoneOr::None)] root: NoneOr<&str>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        let given = json!({
            "index": index.into_option(),
            "indexer": indexer.into_option().map(|list| list.items),
            "root": root.into_option(),
        });
        checked(heap, STAGE_INDEX, given)
    }

    /// The documents stage: each document of a file the revision has, its path relative to `root`.
    fn documents<'v>(#[starlark(require = named, default = NoneOr::None)] root: NoneOr<&str>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        checked(heap, STAGE_DOCUMENTS, json!({"root": root.into_option()}))
    }

    /// The definitions stage: the files that define each symbol.
    fn definitions<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_DEFINITIONS, json!({})))
    }

    /// The references stage: each file's connections to the files whose definitions it refers to.
    fn references<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_REFERENCES, json!({})))
    }

    /// The graph stage: the connected files and their references.
    fn graph<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_GRAPH, json!({})))
    }
}
