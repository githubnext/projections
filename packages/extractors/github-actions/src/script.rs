//! The `github-actions-jobs` built-in's Starlark scripts (**experimental**, decision 0210): the module a script loads,
//! `@projections/github-actions`, and the context its stages get over the [`crate::Workflow`]. With the `scripts` feature.
//!
//! The module exports `actions`: the stage names (`actions.JOBS` is [`STAGE_JOBS`], and so on), a factory for each
//! stage (`actions.workflow(".github/workflows/release.yml")`) and `actions.defaults(options)`, the built-in's
//! pipeline. A script's stage goes after the jobs stage and before the graph stage, as a Rust stage that follows a
//! team's conventions does: its context reads the workflow and each job's declaration as plain dicts and lists
//! (copies), and changes a job's label or data, or leaves out a job nothing needs, before the graph is drawn.

use crate::pipeline::{Pipeline, STAGE_GRAPH, STAGE_JOBS, STAGE_WORKFLOW, Stage, graph, jobs, workflow};
use crate::{Job, Options, extract, job, options};
use anyhow::{Result, anyhow, bail};
use projections_extractor_sdk::{Context, Diagnostic, LabelFormat};
use projections_extractor_starlark::{
    Binding, Composed, Runtime, builtin_stage, compose, new_pipeline, parsed, to_data, to_json, to_starlark,
};
use serde_json::{Value as Json, json};
use starlark::any::ProvidesStaticType;
use starlark::environment::{GlobalsBuilder, Methods, MethodsBuilder};
use starlark::eval::Evaluator;
use starlark::values::list::AllocList;
use starlark::values::none::{NoneOr, NoneType};
use starlark::values::{Heap, NoSerialize, StarlarkPagablePanic, StarlarkValue, Value, starlark_value};
use starlark::{starlark_module, starlark_simple_value};
use std::fmt::{self, Display};
use std::rc::Rc;

pub use projections_extractor_starlark::Script;

/// The module a script loads.
pub const SCRIPT_MODULE: &str = "@projections/github-actions";

/// The major version of the script surface: the module's names, the context's methods and the stage names. It's `0`
/// while scripts are experimental, so any release may change it.
pub const SCRIPT_VERSION: u32 = 0;

/// What `github-actions-jobs` offers scripts.
pub const BINDING: Binding = Binding {
    extractor: crate::EXTRACTOR,
    module: SCRIPT_MODULE,
    symbol: "actions",
    version: SCRIPT_VERSION,
    members: actions_module,
    declarations: Vec::new,
};

/// What a value the built-in never copies reads in a script's copy of a declaration, as the other built-ins write it.
const SENSITIVE: &str = "(sensitive value)";

/// The mappings of a job's declaration whose values may be secrets, at any depth: environment variables (`env`, of the
/// job, a step, its container or a service), a registry's login (`credentials`) and what a reusable workflow call
/// passes (`secrets`). The built-in keeps only their names, and a script reads only those too.
const SENSITIVE_MAPPINGS: [&str; 3] = ["env", "credentials", "secrets"];

/// Where a script's stage runs, which says what its context can do.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Window {
    /// Before the jobs stage: no job has been read.
    BeforeJobs,
    /// After the jobs stage and before the graph stage: the jobs are read and not yet drawn.
    Jobs,
    /// After the graph stage: the jobs are drawn, so a change would be lost.
    Drawn,
}

/// The extraction `script` composes, of the workflow the definition names at the revision `cx` examines: as
/// [`extract`] gives it, with the pipeline the script's `pipeline(options, inputs)` returns, and the warnings its
/// stages reported.
pub fn collect_script(cx: &Context, script: &Script) -> Result<Json> {
    // A script is repository code: however the extractor is invoked, it runs only when the run is trusted.
    cx.require_trust()?;
    let definition = cx.definition();
    let options = options(definition)?;
    let inputs = crate::options::script_inputs(definition);
    let (stages, runtime) = compose(script, &BINDING, &options_json(&options), &inputs)?;
    // Once the graph stage has run, the jobs are drawn, whatever runs after it.
    let (mut read, mut drawn) = (false, false);
    let mut made_stages = Vec::with_capacity(stages.len());
    for stage in stages {
        let named = |wanted: &str| matches!(&stage, Composed::Builtin { name, .. } if name == wanted);
        let (reads, draws) = (named(STAGE_JOBS), named(STAGE_GRAPH));
        made_stages.push(made(stage, &runtime, window(read, drawn))?);
        read |= reads;
        drawn |= draws;
    }
    let pipeline = Pipeline::from(made_stages);
    let extraction = extract(cx, |_| pipeline);
    for warning in runtime.take_warnings() {
        cx.warn(warning);
    }
    extraction
}

/// Where a stage runs, after the jobs stage (`read`) and the graph stage (`drawn`) have run or not: no jobs before the
/// jobs stage, whatever ran before it.
fn window(read: bool, drawn: bool) -> Window {
    if !read {
        Window::BeforeJobs
    } else if drawn {
        Window::Drawn
    } else {
        Window::Jobs
    }
}

/// The options a script's `pipeline` receives, as the built-in read them.
fn options_json(options: &Options) -> Json {
    json!({"workflowPath": options.workflow_path})
}

/// The stage `composed` names: one of the built-in's own, made by its factory, or the script's, run over the context in
/// `window`.
fn made(composed: Composed, runtime: &Rc<Runtime>, window: Window) -> Result<Stage> {
    match composed {
        Composed::Builtin { name, options } => builtin(&name, &options),
        Composed::Script { name, run, .. } => {
            let runtime = Rc::clone(runtime);
            let stage = name.clone();
            Ok(Stage::new(&name, move |workflow| {
                // A revision without the workflow (before it was added) has no jobs, and the built-in's stages skip it.
                if workflow.absent {
                    return Ok(());
                }
                let mut host = Host {
                    path: workflow.path.clone(),
                    name: workflow.document.get("name").cloned().unwrap_or(Json::Null),
                    events: workflow.events.clone(),
                    jobs: &mut workflow.jobs,
                    runtime: &runtime,
                    stage: &stage,
                    window,
                };
                runtime.run_stage(&stage, &run, WorkflowContext, &mut host)
            }))
        }
    }
}

/// The built-in's own stage `name`, made by its factory from `given`, its part of the options.
fn builtin(name: &str, given: &Json) -> Result<Stage> {
    Ok(match name {
        STAGE_WORKFLOW => workflow(given["path"].as_str().unwrap_or_default().to_owned()),
        STAGE_JOBS => jobs(),
        STAGE_GRAPH => graph(),
        _ => bail!("github-actions-jobs has no stage named {name}"),
    })
}

/// The members of `actions`: the stage names, a factory for each stage, and `defaults`.
#[starlark_module]
fn actions_module(builder: &mut GlobalsBuilder) {
    const WORKFLOW: &str = STAGE_WORKFLOW;
    const JOBS: &str = STAGE_JOBS;
    const GRAPH: &str = STAGE_GRAPH;
    /// The major version of the script surface this CLI offers.
    const VERSION: i32 = SCRIPT_VERSION as i32;

    /// The built-in's pipeline: its stages in order, the workflow stage given `options`' `workflowPath`.
    fn defaults<'v>(options: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let options = to_json(options, "options")?;
        let path = options["workflowPath"].as_str().unwrap_or_default();
        crate::options::workflow_path(path)?;
        let stages = vec![
            builtin_stage(heap, STAGE_WORKFLOW, json!({"path": path})),
            builtin_stage(heap, STAGE_JOBS, json!({})),
            builtin_stage(heap, STAGE_GRAPH, json!({})),
        ];
        Ok(new_pipeline(heap, stages))
    }

    /// The workflow stage: parses the workflow at `path`, relative to the repository, and reads what starts it.
    fn workflow<'v>(#[starlark(require = pos)] path: &str, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        crate::options::workflow_path(path)?;
        Ok(builtin_stage(heap, STAGE_WORKFLOW, json!({"path": path})))
    }

    /// The jobs stage: each job, its `needs`, label and details.
    fn jobs<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_JOBS, json!({})))
    }

    /// The graph stage: the trigger and the jobs, and the relationships between them.
    fn graph<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_GRAPH, json!({})))
    }
}

/// What a script's stage reads and changes through its context: the workflow's path, name and events, its jobs, where
/// the stage runs, and the run it's part of. The evaluator holds it while the stage runs, and the context's methods
/// reach it there.
#[derive(ProvidesStaticType)]
struct Host<'a> {
    path: String,
    name: Json,
    events: Vec<Json>,
    jobs: &'a mut Vec<Job>,
    runtime: &'a Runtime,
    stage: &'a str,
    window: Window,
}

/// The context a script's stage function receives: its methods read and change the workflow's jobs.
#[derive(Debug, ProvidesStaticType, NoSerialize, allocative::Allocative, StarlarkPagablePanic)]
struct WorkflowContext;

starlark_simple_value!(WorkflowContext);

impl Display for WorkflowContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "actions.context")
    }
}

#[starlark_value(type = "actions.context")]
impl<'v> StarlarkValue<'v> for WorkflowContext {
    fn get_methods() -> Option<&'static Methods> {
        starlark::methods_static!(METHODS = context_methods);
        Some(METHODS.methods())
    }
}

/// The run's host, which the evaluator holds while a stage runs, once the jobs stage has read the jobs.
fn host<'a, 'e>(eval: &'a mut Evaluator<'_, '_, 'e>) -> anyhow::Result<&'a mut Host<'e>> {
    let host = eval
        .extra_mut
        .as_deref_mut()
        .and_then(|extra| extra.downcast_mut::<Host<'e>>())
        .ok_or_else(|| anyhow!("The context is only usable while its stage runs"))?;
    if host.window == Window::BeforeJobs {
        bail!("The jobs are read by {STAGE_JOBS}: put this stage after it");
    }
    Ok(host)
}

/// The host, for a method that changes a job: one that runs after the graph stage would change nothing drawn.
fn writable<'a, 'e>(eval: &'a mut Evaluator<'_, '_, 'e>, method: &str) -> anyhow::Result<&'a mut Host<'e>> {
    let host = host(eval)?;
    if host.window == Window::Drawn {
        bail!("{method} changes a job, which {STAGE_GRAPH} has drawn already: put this stage before it, after {STAGE_JOBS}");
    }
    Ok(host)
}

/// The job `id` (its key under `jobs`), or a failure saying the workflow declares none so.
fn known<'j>(jobs: &'j mut [Job], id: &str) -> anyhow::Result<&'j mut Job> {
    jobs.iter_mut()
        .find(|job| job.id == id)
        .ok_or_else(|| anyhow!("The workflow declares no job {id:?}"))
}

/// `value`, part of a job's declaration, with the values of its [`SENSITIVE_MAPPINGS`] read [`SENSITIVE`], at any depth.
fn redact(value: &mut Json) {
    match value {
        Json::Object(fields) => {
            for (key, field) in fields.iter_mut() {
                match field.as_object_mut().filter(|_| SENSITIVE_MAPPINGS.contains(&key.as_str())) {
                    Some(entries) => entries.values_mut().for_each(|entry| *entry = json!(SENSITIVE)),
                    None => redact(field),
                }
            }
        }
        Json::Array(items) => items.iter_mut().for_each(redact),
        _ => {}
    }
}

/// A job as a script reads it (a copy): its `id`, `label` and `needs`, its `declaration` as the workflow writes it but
/// for the values that may be secrets ([`SENSITIVE_MAPPINGS`]), and its `data`, what its entity is drawn with.
fn readable(job: &Job) -> Json {
    let mut view = parsed(&json!({"id": job.id, "label": job.label, "needs": job.needs}));
    let mut declaration = Json::Object(job.declaration.clone());
    redact(&mut declaration);
    view["declaration"] = declaration;
    view["data"] = Json::Object(job.data.clone());
    view
}

#[starlark_module]
fn context_methods(builder: &mut MethodsBuilder) {
    /// The workflow, as a dict (a copy): its `path`, its `name` (or `None`) and its `events`, what starts it, each
    /// `{"event": ..., "filters": ...}`.
    fn workflow<'v>(#[starlark(this)] _this: Value<'v>, eval: &mut Evaluator<'v, '_, '_>) -> anyhow::Result<Value<'v>> {
        let heap = eval.heap();
        let host = host(eval)?;
        let mut view = parsed(&json!({"path": host.path}));
        view["name"] = host.name.clone();
        view["events"] = Json::Array(host.events.clone());
        Ok(to_starlark(heap, &view))
    }

    /// The jobs, in the order of their IDs (their keys under `jobs`), as dicts (copies).
    fn jobs<'v>(#[starlark(this)] _this: Value<'v>, eval: &mut Evaluator<'v, '_, '_>) -> anyhow::Result<Value<'v>> {
        let heap = eval.heap();
        let host = host(eval)?;
        let jobs: Vec<Value<'v>> = host.jobs.iter().map(|job| to_starlark(heap, &readable(job))).collect();
        Ok(heap.alloc(AllocList(jobs)))
    }

    /// The job `id` (its key under `jobs`), as a dict (a copy), or `None`.
    fn job<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] id: &str,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        let heap = eval.heap();
        let host = host(eval)?;
        let found = host.jobs.iter().find(|job| job.id == id).map_or(Json::Null, readable);
        Ok(to_starlark(heap, &found))
    }

    /// Sets the job `id`'s label, which its entity is drawn with, as text its author wrote.
    fn label<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] id: &str,
        #[starlark(require = pos)] label: &str,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        if label.is_empty() {
            bail!("A job's label is a nonempty string");
        }
        let host = writable(eval, "label")?;
        let job = known(host.jobs, id)?;
        job.label = label.to_owned();
        job.label_format = Some(LabelFormat::Text);
        Ok(NoneType)
    }

    /// Sets the value `name` of the job `id` (its `data[name]`): a string, number, bool or `None`. What the workflow
    /// declares about the job, such as its `runsOn`, isn't a script's to change.
    fn value<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] id: &str,
        #[starlark(require = pos)] name: &str,
        #[starlark(require = pos)] value: Value<'v>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let value = to_data(value, "a value")?;
        if value.is_array() || value.is_object() {
            bail!("A job's value is a string, number, bool or None, not a list or dict");
        } else if name.is_empty() {
            bail!("A value's name is a nonempty string, such as \"environment\"");
        }
        let host = writable(eval, "value")?;
        let job = known(host.jobs, id)?;
        // What the workflow declares about the job, and what it may declare even where it declares none, is the
        // workflow's.
        if job::declarable(&job.declaration).contains(&name) || job::details(&job.declaration).contains_key(name) {
            bail!("{id}'s {name:?} is what the workflow declares: name the script's own, such as \"owner\"");
        }
        job.data.insert(name.to_owned(), value);
        Ok(NoneType)
    }

    /// Leaves out the job `id`, which no other job may need: the graph would otherwise draw the jobs that need it as
    /// if they didn't.
    fn remove<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] id: &str,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let host = writable(eval, "remove")?;
        known(host.jobs, id)?;
        let dependents: Vec<&str> = host
            .jobs
            .iter()
            .filter(|job| job.needs.iter().any(|need| need == id))
            .map(|job| job.id.as_str())
            .collect();
        if !dependents.is_empty() {
            bail!(
                "{} needs {id}, so it can't be left out: leave them out first",
                dependents.join(", ")
            );
        }
        host.jobs.retain(|job| job.id != id);
        Ok(NoneType)
    }

    /// Reports `message` as one of the extraction's warnings, at the workflow file when `at` names a job, or else at
    /// the script's line.
    fn warn<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] message: &str,
        #[starlark(require = named, default = NoneOr::None)] at: NoneOr<&str>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let runtime = host(eval)?.runtime;
        let evidence = runtime.evidence(eval);
        let host = host(eval)?;
        let mut warning = Diagnostic::new(message);
        match at.into_option() {
            Some(id) => {
                known(host.jobs, id)?;
                warning = warning.at(&host.path, None);
            }
            None => {
                if let Some(source) = evidence["source"].as_str() {
                    warning = warning.at(source, evidence["location"]["line"].as_u64());
                }
            }
        }
        warning.code = Some(host.stage.to_owned());
        host.runtime.warn(warning);
        Ok(NoneType)
    }
}
