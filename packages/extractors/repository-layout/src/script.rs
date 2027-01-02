//! The `repository-map` built-in's Starlark scripts (**experimental**, decision 0210): the module a script loads,
//! `@projections/repository-layout`, over the tree the tree stage draws. With the `scripts` feature.
//!
//! The module exports `layout`: the stage names (`layout.TREE` is [`STAGE_TREE`], and so on), a factory for each stage
//! (`layout.files(exclude = ["vendor/**"])`) and `layout.defaults(options)`, the built-in's pipeline. A script's stage
//! goes after the tree stage and gets the shared graph context ([`GraphContext`](projections_extractor_starlark::GraphContext)): it reads the directories and files;
//! sets values of its own; removes a file, or a directory with everything in it; adds entities and relationships; and
//! reports warnings. What the revision's files say (a file's path, size and lines) stays as they say it, and only the
//! tree stage draws what contains what.

use crate::pipeline::{Pipeline, STAGE_FILES, STAGE_LINES, STAGE_TREE, Stage, files, lines, tree};
use crate::{Options, extract, options};
use anyhow::{Result, anyhow, bail};
use projections_extractor_sdk::Context;
use projections_extractor_starlark::{
    Binding, Composed, DrawnValues, GraphHost, GraphRules, Runtime, builtin_stage, compose, new_pipeline, to_json,
};
use serde_json::{Map, Value as Json, json};
use starlark::environment::GlobalsBuilder;
use starlark::starlark_module;
use starlark::values::none::NoneOr;
use starlark::values::{Heap, Value};
use std::rc::Rc;

pub use projections_extractor_starlark::Script;

/// The module a script loads.
pub const SCRIPT_MODULE: &str = "@projections/repository-layout";

/// The major version of the script surface: the module's names, the context's methods and the stage names. It's `0`
/// while scripts are experimental, so any release may change it.
pub const SCRIPT_VERSION: u32 = 0;

/// What `repository-map` offers scripts.
pub const BINDING: Binding = Binding {
    extractor: crate::EXTRACTOR,
    module: SCRIPT_MODULE,
    symbol: "layout",
    version: SCRIPT_VERSION,
    members: layout_module,
    declarations: Vec::new,
};

/// The inputs the files and lines stages read, which a script's `pipeline` receives as its options.
const OPTION_NAMES: [&str; 3] = ["include", "exclude", "lines"];

/// What the graph context says and keeps for `repository-map`.
const RULES: GraphRules = GraphRules {
    noun: "file or directory",
    drawn_by: STAGE_TREE,
    drawn_from: "the revision's files",
    // What the revision's files say of each: never a script's to say, even on an entity of its own.
    drawn_values: &["path", "size", "lines"],
    drawn_ids: &["directory:", "file:", "contains:"],
    // The tree is the revision's directories: a script's `contains` would give a file a second parent.
    drawn_kinds: &["contains"],
    owns: &[],
};

/// The extraction `script` composes at the revision `cx` examines: as [`extract`] gives it, with the pipeline the
/// script's `pipeline(options, inputs)` returns, and the warnings its stages reported.
pub fn collect_script(cx: &Context, script: &Script) -> Result<Json> {
    // A script is repository code: however the extractor is invoked, it runs only when the run is trusted.
    cx.require_trust()?;
    let definition = cx.definition();
    let defined = options(definition)?;
    let inputs = crate::options::script_inputs(definition);
    let (stages, runtime) = compose(script, &BINDING, &options_json(&inputs), &inputs)?;
    let recorded = DrawnValues::default();
    // A stage before the tree stage has no files or directories to read or change: they're drawn there.
    let mut drawn = false;
    let mut made_stages = Vec::with_capacity(stages.len());
    for stage in stages {
        let is_tree = matches!(&stage, Composed::Builtin { name, .. } if name == STAGE_TREE);
        made_stages.push(made(stage, &runtime, drawn, &recorded, defined.limit)?);
        drawn |= is_tree;
    }
    let pipeline = Pipeline::from(made_stages);
    let extraction = extract(cx, |_| pipeline);
    for warning in runtime.take_warnings() {
        cx.warn(warning);
    }
    extraction
}

/// The options a script's `pipeline` receives: the inputs the files and lines stages read, as the definition gives them.
fn options_json(inputs: &Json) -> Json {
    let given: Map<String, Json> = OPTION_NAMES
        .iter()
        .filter_map(|name| inputs.get(*name).map(|value| ((*name).to_owned(), value.clone())))
        .collect();
    Json::Object(given)
}

/// The stage `composed` names: one of the built-in's own, made by its factory with the definition's entity `limit`, or
/// the script's, run over the graph context. `drawn` says whether the tree stage runs before it.
fn made(composed: Composed, runtime: &Rc<Runtime>, drawn: bool, recorded: &DrawnValues, limit: usize) -> Result<Stage> {
    match composed {
        Composed::Builtin { name, options } => builtin(&name, &options, limit),
        Composed::Script { name, run, .. } => {
            let (runtime, recorded) = (Rc::clone(runtime), recorded.clone());
            let stage = name.clone();
            Ok(Stage::new(&name, move |layout| {
                if drawn {
                    recorded.record(&layout.entities);
                }
                let host = GraphHost {
                    entities: &mut layout.entities,
                    relationships: &mut layout.relationships,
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

/// The options `given` names, read and checked as the definition's inputs of the same names are, so a factory fails as
/// the definition would.
fn read(given: &Json) -> Result<Options> {
    Options::read(&json!({"inputs": given}))
}

/// The built-in's own stage `name`, made by its factory from `given`, its part of the options, with the definition's
/// entity `limit`, which a script never raises.
fn builtin(name: &str, given: &Json, limit: usize) -> Result<Stage> {
    Ok(match name {
        STAGE_FILES => {
            let options = read(given)?;
            files(options.include, options.exclude)
        }
        STAGE_LINES => lines(read(given)?.lines, limit),
        STAGE_TREE => tree(limit),
        _ => bail!("repository-map has no stage named {name}"),
    })
}

/// The built-in's stage `name` with `given`, its part of the options, checked as the inputs of the same names are, so
/// a factory given what the definition couldn't hold fails at the script's line.
fn checked<'v>(heap: Heap<'v>, name: &str, given: Json) -> anyhow::Result<Value<'v>> {
    read(&given).map_err(|error| anyhow!("{name}'s arguments: {error:#}"))?;
    Ok(builtin_stage(heap, name, given))
}

/// `given` without the options a script left `None`.
fn named(given: &[(&str, Option<Json>)]) -> Json {
    let given = given.iter().filter_map(|(name, value)| Some(((*name).to_owned(), value.clone()?)));
    Json::Object(given.collect())
}

/// The members of `layout`: the stage names, a factory for each stage, and `defaults`.
#[starlark_module]
fn layout_module(builder: &mut GlobalsBuilder) {
    const FILES: &str = STAGE_FILES;
    const LINES: &str = STAGE_LINES;
    const TREE: &str = STAGE_TREE;
    /// The major version of the script surface this CLI offers.
    const VERSION: i32 = SCRIPT_VERSION as i32;

    /// The built-in's pipeline: its stages in order, each given its part of `options`.
    fn defaults<'v>(options: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let options = options_json(&to_json(options, "options")?);
        let stages = vec![
            checked(
                heap,
                STAGE_FILES,
                named(&[
                    ("include", options.get("include").cloned()),
                    ("exclude", options.get("exclude").cloned()),
                ]),
            )?,
            checked(heap, STAGE_LINES, named(&[("lines", options.get("lines").cloned())]))?,
            builtin_stage(heap, STAGE_TREE, json!({})),
        ];
        Ok(new_pipeline(heap, stages))
    }

    /// The files stage: the revision's files `include` and `exclude` select, as the definition's inputs of the same
    /// names do, each with its size.
    fn files<'v>(
        #[starlark(require = named, default = NoneOr::None)] include: NoneOr<Value<'v>>,
        #[starlark(require = named, default = NoneOr::None)] exclude: NoneOr<Value<'v>>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        let include = include.into_option().map(|value| to_json(value, "files's include")).transpose()?;
        let exclude = exclude.into_option().map(|value| to_json(value, "files's exclude")).transpose()?;
        checked(heap, STAGE_FILES, named(&[("include", include), ("exclude", exclude)]))
    }

    /// The lines stage: each text file's lines, when `count` asks.
    fn lines<'v>(#[starlark(require = named, default = false)] count: bool, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        checked(heap, STAGE_LINES, json!({"lines": count}))
    }

    /// The tree stage: the directories and files, each inside its parent.
    fn tree<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_TREE, json!({})))
    }
}
