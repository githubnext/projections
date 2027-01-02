//! The `terraform-modules` built-in's Starlark scripts (**experimental**, decision 0210): the module a script loads,
//! `@projections/terraform`, and the context its stages get over the entities the graph stage draws. With the `scripts`
//! feature.
//!
//! The module exports `terraform`: the stage names (`terraform.GRAPH` is [`STAGE_GRAPH`], and so on), a factory for each
//! stage (`terraform.files(include = ["infra/**"])`, `terraform.configuration(secrets = ["*_dsn"])`) and
//! `terraform.defaults(options)`, the built-in's pipeline. A script's stage goes after the graph stage: its context
//! reads the modules and declarations drawn there as plain dicts and lists (copies), their values as written with the
//! values of names that hold a secret already replaced, and writes to them, so a script can't leave a relationship
//! pointing at a removed entity. Which names hold a secret is data a script gives the configuration stage, never code
//! that runs while the files are read.

use crate::pipeline::{Pipeline, STAGE_CONFIGURATION, STAGE_FILES, STAGE_GRAPH, Stage, files, graph_stage};
use crate::{Options, Secret, extract, options};
use anyhow::{Result, anyhow, bail};
use projections_extractor_sdk::{Context, glob};
use projections_extractor_starlark::{
    Binding, Composed, DIRECTORY_ADDRESSES, GraphHost, GraphRules, Runtime, UNNAMESPACED, builtin_stage, compose, new_pipeline, to_json,
};
use serde_json::{Value as Json, json};
use starlark::environment::GlobalsBuilder;
use starlark::starlark_module;
use starlark::values::list::UnpackList;
use starlark::values::{Heap, Value};
use std::rc::Rc;

pub use projections_extractor_starlark::Script;

/// The module a script loads.
pub const SCRIPT_MODULE: &str = "@projections/terraform";

/// The major version of the script surface: the module's names, the context's methods and the stage names. It's `0`
/// while scripts are experimental, so any release may change it.
pub const SCRIPT_VERSION: u32 = 0;

/// What `terraform-modules` offers scripts.
pub const BINDING: Binding = Binding {
    extractor: crate::EXTRACTOR,
    module: SCRIPT_MODULE,
    symbol: "terraform",
    version: SCRIPT_VERSION,
    members: terraform_module,
    declarations: Vec::new,
};

/// What the graph context says and keeps for `terraform-modules`: the values of an entity the graph stage writes from
/// what the files declare, which a script setting would misstate.
const RULES: GraphRules = GraphRules {
    noun: "module or declaration",
    drawn_by: STAGE_GRAPH,
    drawn_from: "the files",
    drawn_values: &DRAWN,
    // A module, a declaration's address in the root module, which has no namespace of its own, and one in another
    // directory, prefixed with it (`app:aws_instance.web`, or `modules/db:…`, whose `/` makes it no namespace).
    drawn_ids: &["module:", UNNAMESPACED, DIRECTORY_ADDRESSES],
    drawn_kinds: &[],
    owns: &[],
};

/// The values of an entity the graph stage writes from what the files declare.
const DRAWN: [&str; 9] = [
    "address",
    "module",
    "type",
    "provider",
    "source",
    "version",
    "localModule",
    "values",
    "directory",
];

/// The extraction `script` composes, of the `.tf` files the definition selects at the revision `cx` examines: as
/// [`extract`] gives it, with the pipeline the script's `pipeline(options, inputs)` returns, and the warnings its stages
/// reported.
pub fn collect_script(cx: &Context, script: &Script) -> Result<Json> {
    // A script is repository code: however the extractor is invoked, it runs only when the run is trusted.
    cx.require_trust()?;
    let definition = cx.definition();
    let options = options(definition)?;
    let inputs = crate::options::script_inputs(definition);
    let (stages, runtime) = compose(script, &BINDING, &options_json(&options), &inputs)?;
    // A stage before the graph stage has no entities to read or change: they're drawn there.
    let mut drawn = false;
    let mut made_stages = Vec::with_capacity(stages.len());
    for stage in stages {
        let is_graph = matches!(&stage, Composed::Builtin { name, .. } if name == STAGE_GRAPH);
        made_stages.push(made(stage, &runtime, drawn)?);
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
    json!({"include": options.include, "exclude": options.exclude})
}

/// The stage `composed` names: one of the built-in's own, made by its factory, or the script's, run over the context.
/// `drawn` says whether the graph stage runs before it.
fn made(composed: Composed, runtime: &Rc<Runtime>, drawn: bool) -> Result<Stage> {
    match composed {
        Composed::Builtin { name, options } => builtin(&name, &options),
        Composed::Script { name, run, .. } => {
            let runtime = Rc::clone(runtime);
            let stage = name.clone();
            Ok(Stage::new(&name, move |database| {
                let host = GraphHost {
                    entities: &mut database.entities,
                    relationships: &mut database.relationships,
                    runtime: &runtime,
                    stage: &stage,
                    drawn,
                    rules: &RULES,
                    recorded: None,
                    lookup: &projections_extractor_starlark::Lookup::default(),
                };
                host.run(&run)
            }))
        }
    }
}

/// Whether a name holds a secret by the globs `given` lists (each a nonempty string), or `None` when it lists none.
fn secret_patterns(given: &Json) -> Result<Option<Rc<Secret>>> {
    let mut patterns = vec![];
    for pattern in given.as_array().into_iter().flatten() {
        let Some(pattern) = pattern.as_str().filter(|pattern| !pattern.is_empty()) else {
            bail!("A secret's name pattern is a nonempty string, such as \"*_dsn\"");
        };
        patterns.push(glob(pattern).map_err(|error| anyhow!("The secret name pattern {pattern:?} isn't a glob: {error:#}"))?);
    }
    if patterns.is_empty() {
        return Ok(None);
    }
    Ok(Some(Rc::new(move |name: &str| {
        patterns.iter().any(|pattern| pattern.is_match(name))
    })))
}

/// The built-in's own stage `name`, made by its factory from `given`, its part of the options.
fn builtin(name: &str, given: &Json) -> Result<Stage> {
    Ok(match name {
        STAGE_FILES => {
            let options = crate::options::stage_options(given)?;
            files(options.include, options.exclude)
        }
        STAGE_CONFIGURATION => {
            let extra = secret_patterns(&given["secrets"])?;
            Stage::new(STAGE_CONFIGURATION, move |database| {
                if let Some(extra) = &extra {
                    let (rule, extra) = (Rc::clone(&database.secret), Rc::clone(extra));
                    database.secret = Rc::new(move |name| rule(name) || extra(name));
                }
                database.read_configuration()
            })
        }
        STAGE_GRAPH => graph_stage(),
        _ => bail!("terraform-modules has no stage named {name}"),
    })
}

/// The members of `terraform`: the stage names, a factory for each stage, and `defaults`.
#[starlark_module]
fn terraform_module(builder: &mut GlobalsBuilder) {
    const FILES: &str = STAGE_FILES;
    const CONFIGURATION: &str = STAGE_CONFIGURATION;
    const GRAPH: &str = STAGE_GRAPH;
    /// The major version of the script surface this CLI offers.
    const VERSION: i32 = SCRIPT_VERSION as i32;

    /// The built-in's pipeline: its stages in order, the files stage given `options`' `include` and `exclude`.
    fn defaults<'v>(options: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let options = to_json(options, "options")?;
        let given = json!({"include": options["include"], "exclude": options["exclude"]});
        crate::options::stage_options(&given)?;
        let stages = vec![
            builtin_stage(heap, STAGE_FILES, given),
            builtin_stage(heap, STAGE_CONFIGURATION, json!({})),
            builtin_stage(heap, STAGE_GRAPH, json!({})),
        ];
        Ok(new_pipeline(heap, stages))
    }

    /// The files stage: the `.tf` files the globs `include` selects (every one when it names none) but those `exclude`
    /// and `.terraform` directories hold.
    fn files<'v>(
        #[starlark(require = named, default = UnpackList::default())] include: UnpackList<String>,
        #[starlark(require = named, default = UnpackList::default())] exclude: UnpackList<String>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        let given = json!({"include": include.items, "exclude": exclude.items});
        crate::options::stage_options(&given).map_err(|error| anyhow!("{STAGE_FILES}'s arguments: {error:#}"))?;
        Ok(builtin_stage(heap, STAGE_FILES, given))
    }

    /// The configuration stage: the files' modules and declarations, the values written out in full under a name that
    /// holds a secret replaced: a name the built-in's rule says does (`password`, `client_secret`, …), or one a glob of
    /// `secrets` matches, as written (`*_dsn`).
    fn configuration<'v>(
        #[starlark(require = named, default = UnpackList::default())] secrets: UnpackList<String>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        let given = json!({"secrets": secrets.items});
        secret_patterns(&given["secrets"])?;
        Ok(builtin_stage(heap, STAGE_CONFIGURATION, given))
    }

    /// The graph stage: each module and declaration, and the references between them.
    fn graph<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_GRAPH, json!({})))
    }
}
