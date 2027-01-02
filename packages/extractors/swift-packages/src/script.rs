//! The `swift-package-dependencies` built-in's Starlark scripts (**experimental**, decision 0210): the module a script loads,
//! `@projections/swift`, over the graph the graph stage draws. With the `scripts` feature.
//!
//! The module exports `swift`: the stage names (`swift.GRAPH` is [`STAGE_GRAPH`], and so on), a factory for each
//! stage and `swift.defaults(options)`, the built-in's pipeline. A script's stage goes after the graph stage and gets
//! the shared graph context ([`GraphContext`](projections_extractor_starlark::GraphContext)) over what the graph stage drew: it reads it, sets values of its own,
//! removes an entity with every relationship to it, adds entities and relationships, and reports warnings. What
//! the manifests and Package.resolved says stays as it says it.

use crate::constants::{STAGE_GRAPH, STAGE_LIMITATIONS, STAGE_PACKAGES, STAGE_PINS};
use crate::pipeline::{Pipeline, Stage, graph, limitations_stage, packages, pins};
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
pub const SCRIPT_MODULE: &str = "@projections/swift";

/// The major version of the script surface: the module's names, the context's methods and the stage names. It's `0`
/// while scripts are experimental, so any release may change it.
pub const SCRIPT_VERSION: u32 = 0;

/// What `swift-package-dependencies` offers scripts.
pub const BINDING: Binding = Binding {
    extractor: crate::EXTRACTOR,
    module: SCRIPT_MODULE,
    symbol: "swift",
    version: SCRIPT_VERSION,
    members: swift_module,
    declarations: Vec::new,
};

/// What the graph context says and keeps for `swift-package-dependencies`.
const RULES: GraphRules = GraphRules {
    noun: "package, target or product",
    drawn_by: STAGE_GRAPH,
    drawn_from: "the manifests and Package.resolved",
    // Every name the drawing stage may write on what it draws, including ones it writes only when the source has
    // them: a script never supplies one, even where the built-in drew none.
    drawn_values: &[
        "package",
        "type",
        "path",
        "linkage",
        "source",
        "location",
        "requirement",
        "transitive",
        "version",
        "revision",
        "branch",
    ],
    drawn_ids: &["swiftpm:"],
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
    match &options.mode {
        crate::Mode::Static => json!({"root": options.root, "manifest": "static"}),
        crate::Mode::Imported(path) => json!({"root": options.root, "manifestJsonPath": path}),
        crate::Mode::DumpPackage { swift } => json!({"root": options.root, "manifest": "dump-package", "swiftPath": swift}),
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
                // The root package is absent at this revision: the extraction is absent, so a stage after the graph has nothing to read or add to.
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

/// The built-in's own stage `name`, made by its factory from `given`, its part of the options.
/// A stage that runs `swift package dump-package` runs it only as `defined`, the definition's own options, say.
fn builtin(name: &str, given: &Json, defined: &Options) -> Result<Stage> {
    Ok(match name {
        STAGE_PACKAGES => {
            let options = crate::options::stage_options(given)?;
            let runs = matches!(options.mode, crate::Mode::DumpPackage { .. });
            let as_defined = (&options.root, &options.mode) == (&defined.root, &defined.mode);
            runs_as_defined(STAGE_PACKAGES, "swift package dump-package", runs, as_defined)?;
            packages(options.root, options.mode)
        }
        STAGE_PINS => {
            let options = crate::options::stage_options(given)?;
            pins(options.root)
        }
        STAGE_GRAPH => graph(),
        STAGE_LIMITATIONS => limitations_stage(),
        _ => bail!("swift-package-dependencies has no stage named {name}"),
    })
}

/// The built-in's stage `name` with `given`, its part of the options, checked as the inputs of the same names are, so
/// a factory given what the definition couldn't hold fails at the script's line.
fn checked<'v>(heap: Heap<'v>, name: &str, given: Json) -> anyhow::Result<Value<'v>> {
    crate::options::stage_options(&given).map_err(|error| anyhow!("{name}'s arguments: {error:#}"))?;
    Ok(builtin_stage(heap, name, given))
}

/// The members of `swift`: the stage names, a factory for each stage, and `defaults`.
#[starlark_module]
fn swift_module(builder: &mut GlobalsBuilder) {
    const PACKAGES: &str = STAGE_PACKAGES;
    const PINS: &str = STAGE_PINS;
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
                STAGE_PACKAGES,
                json!({"root": options["root"], "manifest": options["manifest"], "manifestJsonPath": options["manifestJsonPath"], "swiftPath": options["swiftPath"]}),
            )?,
            checked(heap, STAGE_PINS, json!({"root": options["root"]}))?,
            builtin_stage(heap, STAGE_GRAPH, json!({})),
            builtin_stage(heap, STAGE_LIMITATIONS, json!({})),
        ];
        Ok(new_pipeline(heap, stages))
    }

    /// The packages stage: the package in `root` (the repository's root by default) and every local package it depends on, its manifest read statically (`manifest = "static"`, the default), by `swift package dump-package` (`"dump-package"`, run with `swift_path`), or from the dump-package output `manifest_json_path` holds.
    fn packages<'v>(
        #[starlark(require = named, default = NoneOr::None)] root: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] manifest: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] manifest_json_path: NoneOr<&str>,
        #[starlark(require = named, default = NoneOr::None)] swift_path: NoneOr<&str>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        checked(
            heap,
            STAGE_PACKAGES,
            json!({"root": root.into_option(), "manifest": manifest.into_option(), "manifestJsonPath": manifest_json_path.into_option(), "swiftPath": swift_path.into_option()}),
        )
    }

    /// The pins stage: what the `Package.resolved` of the package in `root` pins.
    fn pins<'v>(#[starlark(require = named, default = NoneOr::None)] root: NoneOr<&str>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        checked(heap, STAGE_PINS, json!({"root": root.into_option()}))
    }

    /// The graph stage: each package's targets and products and what they depend on.
    fn graph<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_GRAPH, json!({})))
    }

    /// The limitations stage: the version-specific manifests a static read left out.
    fn limitations<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_LIMITATIONS, json!({})))
    }
}
