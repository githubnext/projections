//! The `command-output` built-in's Starlark scripts (**experimental**, decision 0210): the module a script loads,
//! `@projections/command-results`, and the context its stages get over what the commands printed. With the `scripts`
//! feature.
//!
//! The module exports `results`: the stage names (`results.RUN` is [`STAGE_RUN`], and so on), a factory for each stage
//! and `results.defaults(options)`, the built-in's pipeline. A script only shapes what the built-in's run stage
//! captured: it never runs a command, and its commands stage runs only the commands the definition names, as the
//! definition names them. After the run stage, its context reads each output, replaces its text (checked as a command's
//! own output is), sets values of its own, leaves one out, and reports warnings.

use crate::pipeline::{
    GUARANTEE_COMMANDS_READ, GUARANTEE_OUTPUTS_CAPTURED, GUARANTEE_OUTPUTS_DRAWN, Pipeline, STAGE_COMMANDS, STAGE_ENTITIES, STAGE_RUN,
    Stage, commands, defaults, entities, guarantees, run_stage,
};
use crate::{Captured, Command, Options, check_output, extract, options, read_commands};
use anyhow::{Result, anyhow, bail};
use projections_extractor_sdk::{Context, Diagnostic};
use projections_extractor_starlark::{
    Binding, Composed, Declared, Given, Runtime, builtin_stage, compose, declared_by, export_guarantees, literal_to_starlark, make_stages,
    new_pipeline, parsed, runs_as_defined, to_data, to_json, to_starlark,
};
use serde_json::{Value as Json, json};
use starlark::any::ProvidesStaticType;
use starlark::environment::{GlobalsBuilder, Methods, MethodsBuilder};
use starlark::eval::Evaluator;
use starlark::values::list::AllocList;
use starlark::values::none::NoneType;
use starlark::values::{Heap, NoSerialize, StarlarkPagablePanic, StarlarkValue, Value, starlark_value};
use starlark::{starlark_module, starlark_simple_value};
use std::fmt::{self, Display};
use std::rc::Rc;

pub use projections_extractor_starlark::Script;

/// The module a script loads.
pub const SCRIPT_MODULE: &str = "@projections/command-results";

/// The major version of the script surface: the module's names, the context's methods and the stage names. It's `0`
/// while scripts are experimental, so any release may change it.
pub const SCRIPT_VERSION: u32 = 0;

/// What `command-output` offers scripts.
pub const BINDING: Binding = Binding {
    extractor: crate::EXTRACTOR,
    module: SCRIPT_MODULE,
    symbol: "results",
    version: SCRIPT_VERSION,
    members,
    declarations,
};

/// The members of `results`: the module's, and the guarantees its stages give.
fn members(builder: &mut GlobalsBuilder) {
    results_module(builder);
    export_guarantees(
        builder,
        &[
            ("COMMANDS_READ", GUARANTEE_COMMANDS_READ),
            ("OUTPUTS_CAPTURED", GUARANTEE_OUTPUTS_CAPTURED),
            ("OUTPUTS_DRAWN", GUARANTEE_OUTPUTS_DRAWN),
        ],
    );
}

/// What the built-in's stages give and need.
fn declarations() -> Vec<Declared> {
    declared_by(&defaults(&Options::default()))
}

/// The values the entities stage draws on an output from what its command printed and how the definition presents it:
/// never a script's to set as a value (`text` changes through `text`).
const DRAWN_VALUES: [&str; 2] = ["text", "presentation"];

/// Where a script's stage runs, which says what its context can do.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Window {
    /// Before the run stage: nothing is captured yet.
    BeforeRun,
    /// After the run stage and before the entities stage: what each command printed is captured, not yet drawn.
    Captured,
    /// After the entities stage: the outputs are drawn, so a change would be lost.
    Drawn,
}

/// The extraction `script` composes at the revision `cx` examines: as [`extract`] gives it, with the pipeline the
/// script's `pipeline(options, inputs)` returns, and the warnings its stages reported.
pub fn collect_script(cx: &Context, script: &Script) -> Result<Json> {
    // A script is repository code: however the extractor is invoked, it runs only when the run is trusted.
    cx.require_trust()?;
    let definition = cx.definition();
    let defined = options(definition)?.commands;
    let inputs = crate::options::script_inputs(definition);
    let options = json!({"commands": inputs.get("commands").cloned().unwrap_or(Json::Null)});
    let (stages, runtime) = compose(script, &BINDING, &options, &inputs)?;
    // A stage after one that captures the outputs reads them, and once one draws them, they're drawn: each is what a
    // stage before it gave, not which stages ran.
    let made_stages = make_stages(stages, &runtime, &guarantees(), |stage, given| {
        made(stage, &runtime, window(given), &defined)
    })?;
    let pipeline = Pipeline::from(made_stages);
    let extraction = extract(cx, |_| pipeline);
    for warning in runtime.take_warnings() {
        cx.warn(warning);
    }
    extraction
}

/// The window of a stage after the stages that gave `given`.
fn window(given: &Given) -> Window {
    if !given.has(GUARANTEE_OUTPUTS_CAPTURED) {
        Window::BeforeRun
    } else if given.has(GUARANTEE_OUTPUTS_DRAWN) {
        Window::Drawn
    } else {
        Window::Captured
    }
}

/// The stage `composed` names: one of the built-in's own, made by its factory, or the script's, run over the context in
/// `window`.
fn made(composed: Composed, runtime: &Rc<Runtime>, window: Window, defined: &[Command]) -> Result<Stage> {
    match composed {
        Composed::Builtin { name, options } => builtin(&name, &options, defined),
        Composed::Script { name, run, .. } => {
            let runtime = Rc::clone(runtime);
            let stage = name.clone();
            Ok(Stage::new(&name, move |results| {
                let mut host = Host {
                    captured: &mut results.captured,
                    runtime: &runtime,
                    stage: &stage,
                    window,
                };
                runtime.run_stage(&stage, &run, ResultsContext, &mut host)
            }))
        }
    }
}

/// The built-in's own stage `name`, made by its factory from `given`, its part of the options. The commands stage
/// takes only the commands the definition names, `defined`: the CLI checks each program, and keys its cache, by them.
fn builtin(name: &str, given: &Json, defined: &[Command]) -> Result<Stage> {
    Ok(match name {
        STAGE_COMMANDS => {
            if given.get("commands").is_some() {
                let named = read_commands(given)?;
                runs_as_defined(STAGE_COMMANDS, "its commands", true, named == defined)?;
            }
            commands(defined.to_vec())
        }
        STAGE_RUN => run_stage(),
        STAGE_ENTITIES => entities(),
        _ => bail!("command-output has no stage named {name}"),
    })
}

/// The members of `results`: the stage names, a factory for each stage, and `defaults`.
#[starlark_module]
fn results_module(builder: &mut GlobalsBuilder) {
    const COMMANDS: &str = STAGE_COMMANDS;
    const RUN: &str = STAGE_RUN;
    const ENTITIES: &str = STAGE_ENTITIES;
    /// The major version of the script surface this CLI offers.
    const VERSION: i32 = SCRIPT_VERSION as i32;

    /// The built-in's pipeline: its stages in order, the commands stage given `options`' `commands`, which must be the
    /// definition's.
    fn defaults<'v>(options: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let options = to_json(options, "options")?;
        let stages = vec![
            builtin_stage(heap, STAGE_COMMANDS, json!({"commands": options["commands"]})),
            builtin_stage(heap, STAGE_RUN, json!({})),
            builtin_stage(heap, STAGE_ENTITIES, json!({})),
        ];
        Ok(new_pipeline(heap, stages))
    }

    /// The commands stage: the commands the definition names.
    fn commands<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_COMMANDS, json!({})))
    }

    /// The run stage: each command, in order, capturing what it printed.
    fn run<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_RUN, json!({})))
    }

    /// The entities stage: an entity for each output.
    fn entities<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_ENTITIES, json!({})))
    }
}

/// What a script's stage reads and changes through its context: what each command printed, where the stage runs, and
/// the run it's part of. The evaluator holds it while the stage runs, and the context's methods reach it there.
#[derive(ProvidesStaticType)]
struct Host<'a> {
    captured: &'a mut Vec<Captured>,
    runtime: &'a Runtime,
    stage: &'a str,
    window: Window,
}

/// The context a script's stage function receives: its methods read and shape what each command printed.
#[derive(Debug, ProvidesStaticType, NoSerialize, allocative::Allocative, StarlarkPagablePanic)]
struct ResultsContext;

starlark_simple_value!(ResultsContext);

impl Display for ResultsContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "results.context")
    }
}

#[starlark_value(type = "results.context")]
impl<'v> StarlarkValue<'v> for ResultsContext {
    fn get_methods() -> Option<&'static Methods> {
        starlark::methods_static!(METHODS = context_methods);
        Some(METHODS.methods())
    }
}

/// The run's host, which the evaluator holds while a stage runs, once the run stage has captured what each command
/// printed.
fn host<'a, 'e>(eval: &'a mut Evaluator<'_, '_, 'e>) -> anyhow::Result<&'a mut Host<'e>> {
    let host = eval
        .extra_mut
        .as_deref_mut()
        .and_then(|extra| extra.downcast_mut::<Host<'e>>())
        .ok_or_else(|| anyhow!("The context is only usable while its stage runs"))?;
    if host.window == Window::BeforeRun {
        bail!("What each command printed is captured by {STAGE_RUN}, which gives {GUARANTEE_OUTPUTS_CAPTURED}: put this stage after it");
    }
    Ok(host)
}

/// The host, for the method `method`, which changes an output: one that runs after the entities stage would change
/// nothing drawn.
fn writable<'a, 'e>(eval: &'a mut Evaluator<'_, '_, 'e>, method: &str) -> anyhow::Result<&'a mut Host<'e>> {
    let host = host(eval)?;
    if host.window == Window::Drawn {
        bail!("{method} changes an output, which {STAGE_ENTITIES} has drawn already: put this stage before it, after {STAGE_RUN}");
    }
    Ok(host)
}

/// The output of the command `id`, or a failure saying no command the definition names has that ID.
fn known<'c>(captured: &'c mut [Captured], id: &str) -> anyhow::Result<&'c mut Captured> {
    captured
        .iter_mut()
        .find(|captured| captured.command.id == id)
        .ok_or_else(|| anyhow!("No command's output is {id:?}"))
}

/// An output as a script reads it (a copy): its command's `id` and `label`, its `presentation`, its `text` and its
/// `data`, the values stages gave it.
fn readable<'v>(heap: Heap<'v>, captured: &Captured) -> Value<'v> {
    let command = &captured.command;
    let mut view = parsed(
        &json!({"id": command.id, "label": command.label, "presentation": command.presentation.as_str(),
        "text": captured.text}),
    );
    view["data"] = Json::Object(captured.data.clone());
    to_starlark(heap, &view)
}

#[starlark_module]
fn context_methods(builder: &mut MethodsBuilder) {
    /// Each output, in the order the definition names its command, as dicts (copies).
    fn outputs<'v>(#[starlark(this)] _this: Value<'v>, eval: &mut Evaluator<'v, '_, '_>) -> anyhow::Result<Value<'v>> {
        let heap = eval.heap();
        let host = host(eval)?;
        let outputs: Vec<Value<'v>> = host.captured.iter().map(|captured| readable(heap, captured)).collect();
        Ok(heap.alloc(AllocList(outputs)))
    }

    /// The output of the command `id`, as a dict (a copy), or `None`.
    fn output<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] id: &str,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        let heap = eval.heap();
        let host = host(eval)?;
        let found = host.captured.iter().find(|captured| captured.command.id == id);
        Ok(found.map_or_else(|| literal_to_starlark(heap, &Json::Null), |captured| readable(heap, captured)))
    }

    /// Replaces the text of the command `id`'s output, as what it printed is checked: at most 256 KiB of text, without
    /// control characters.
    fn text<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] id: &str,
        #[starlark(require = pos)] text: &str,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let host = writable(eval, "text")?;
        let captured = known(host.captured, id)?;
        check_output(id, text)?;
        captured.text = text.to_owned();
        Ok(NoneType)
    }

    /// Sets the value `name` of the command `id`'s output (its entity's `data[name]`): a string, number, bool or
    /// `None`. Its `text` and `presentation` aren't values a script sets.
    fn value<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] id: &str,
        #[starlark(require = pos)] name: &str,
        #[starlark(require = pos)] value: Value<'v>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let value = to_data(value, "a value")?;
        if value.is_array() || value.is_object() {
            bail!("An output's value is a string, number, bool or None, not a list or dict");
        } else if name.is_empty() {
            bail!("A value's name is a nonempty string, such as \"owner\"");
        } else if DRAWN_VALUES.contains(&name) {
            bail!("{name:?} is what {STAGE_ENTITIES} draws from the command: name the script's own, such as \"owner\"");
        }
        let host = writable(eval, "value")?;
        known(host.captured, id)?.data.insert(name.to_owned(), value);
        Ok(NoneType)
    }

    /// Leaves out the command `id`'s output: it isn't drawn.
    fn remove<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] id: &str,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let host = writable(eval, "remove")?;
        known(host.captured, id)?;
        host.captured.retain(|captured| captured.command.id != id);
        Ok(NoneType)
    }

    /// Reports `message` as one of the extraction's warnings, at the script's line.
    fn warn<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] message: &str,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let runtime = host(eval)?.runtime;
        let evidence = runtime.evidence(eval);
        let host = host(eval)?;
        let mut warning = Diagnostic::new(message);
        if let Some(source) = evidence["source"].as_str() {
            warning = warning.at(source, evidence["location"]["line"].as_u64());
        }
        warning.code = Some(host.stage.to_owned());
        host.runtime.warn(warning);
        Ok(NoneType)
    }
}
