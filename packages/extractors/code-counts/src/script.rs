//! The `code-statistics` built-in's Starlark scripts (**experimental**, decision 0210): the module a script loads,
//! `@projections/code-counts`, and the context its stages get over the [`Statistics`]. With the `scripts` feature.
//!
//! The module exports `counts`: the stage names (`counts.FILES` is [`STAGE_FILES`], and so on), a factory for each
//! stage (`counts.files(exclude = ["vendor/**"])`) and `counts.defaults(options)`, the built-in's pipeline. A script's
//! stage does what a Rust stage that follows a team's conventions does: after the files stage it leaves out a file or
//! classifies it as a test or not; after the counts stage it counts a file toward another group; and after the
//! languages stage it adds a value of its own to a language. Its context reads the files, their counts and the
//! languages as plain dicts and lists (copies).

use crate::pipeline::{
    GUARANTEE_ENTITIES_DRAWN, GUARANTEE_FILES_COUNTED, GUARANTEE_FILES_SELECTED, GUARANTEE_LANGUAGES_ADDED_UP, Pipeline, STAGE_COUNTS,
    STAGE_ENTITIES, STAGE_FILES, STAGE_LANGUAGES, Stage, counts, defaults, entities, files, guarantees, languages,
};
use crate::{Counted, File, Options, Tally, extract, options};
use anyhow::{Result, anyhow, bail};
use projections_extractor_sdk::{Context, Diagnostic};
use projections_extractor_starlark::{
    Binding, Composed, Declared, Given, Runtime, builtin_stage, compose, declared_by, export_guarantees, literal_to_starlark, make_stages,
    new_pipeline, parsed, to_data, to_json, to_starlark,
};
use serde_json::{Map, Value as Json, json};
use starlark::any::ProvidesStaticType;
use starlark::environment::{GlobalsBuilder, Methods, MethodsBuilder};
use starlark::eval::Evaluator;
use starlark::values::list::AllocList;
use starlark::values::none::{NoneOr, NoneType};
use starlark::values::{Heap, NoSerialize, StarlarkPagablePanic, StarlarkValue, Value, starlark_value};
use starlark::{starlark_module, starlark_simple_value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::{self, Display};
use std::rc::Rc;

pub use projections_extractor_starlark::Script;

/// The module a script loads.
pub const SCRIPT_MODULE: &str = "@projections/code-counts";

/// The major version of the script surface: the module's names, the context's methods and the stage names. It's `0`
/// while scripts are experimental, so any release may change it.
pub const SCRIPT_VERSION: u32 = 0;

/// What `code-statistics` offers scripts.
pub const BINDING: Binding = Binding {
    extractor: crate::EXTRACTOR,
    module: SCRIPT_MODULE,
    symbol: "counts",
    version: SCRIPT_VERSION,
    members,
    declarations,
};

/// The members of `counts`: the module's, and the guarantees its stages give.
fn members(builder: &mut GlobalsBuilder) {
    counts_module(builder);
    export_guarantees(
        builder,
        &[
            ("FILES_SELECTED", GUARANTEE_FILES_SELECTED),
            ("FILES_COUNTED", GUARANTEE_FILES_COUNTED),
            ("LANGUAGES_ADDED_UP", GUARANTEE_LANGUAGES_ADDED_UP),
            ("ENTITIES_DRAWN", GUARANTEE_ENTITIES_DRAWN),
        ],
    );
}

/// What the built-in's stages give and need.
fn declarations() -> Vec<Declared> {
    declared_by(&defaults(&Options::default()))
}

/// The inputs the files stage reads, which a script's `pipeline` receives as its options.
const OPTION_NAMES: [&str; 5] = ["include", "exclude", "defaultExcludes", "languages", "tests"];

/// The values the entities stage draws on a language from its counts: never a script's to set, as what was counted.
const DRAWN_VALUES: [&str; 14] = [
    "language",
    "files",
    "code",
    "comment",
    "blank",
    "lines",
    "bytes",
    "testFiles",
    "testCode",
    "testComment",
    "testBlank",
    "testLines",
    "value",
    "unit",
];

/// Where a script's stage runs, which says what its context can do: each window is after the stage before it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(usize)]
enum Window {
    /// Before the files stage: no file has been selected.
    BeforeFiles,
    /// After the files stage: the files are selected, not yet counted.
    Files,
    /// After the counts stage: each file is counted, not yet added up.
    Counted,
    /// After the languages stage: each language's counts are added up, not yet drawn.
    Languages,
    /// After the entities stage: the languages are drawn, so a change would be lost.
    Drawn,
}

/// The extraction `script` composes at the revision `cx` examines: as [`extract`] gives it, with the pipeline the
/// script's `pipeline(options, inputs)` returns, and the warnings its stages reported.
pub fn collect_script(cx: &Context, script: &Script) -> Result<Json> {
    // A script is repository code: however the extractor is invoked, it runs only when the run is trusted.
    cx.require_trust()?;
    let definition = cx.definition();
    options(definition)?;
    let inputs = crate::options::script_inputs(definition);
    let (stages, runtime) = compose(script, &BINDING, &options_json(&inputs), &inputs)?;
    // What the stages before each have given opens its windows: the latest, which closes what the ones before it read,
    // and each: a pipeline may leave out a stage whose guarantee nothing needs, so a later one isn't proof of an earlier.
    let made_stages = make_stages(stages, &runtime, &guarantees(), |stage, given| {
        let ran = Ran::after(given);
        made(stage, &runtime, ran.latest(), ran)
    })?;
    let pipeline = Pipeline::from(made_stages);
    let extraction = extract(cx, |_| pipeline);
    for warning in runtime.take_warnings() {
        cx.warn(warning);
    }
    extraction
}

/// The guarantee that opens each window, in order: a stage after one that gives it runs in it, or a later one.
const OPENED_BY: [(Window, &str); 4] = [
    (Window::Files, GUARANTEE_FILES_SELECTED),
    (Window::Counted, GUARANTEE_FILES_COUNTED),
    (Window::Languages, GUARANTEE_LANGUAGES_ADDED_UP),
    (Window::Drawn, GUARANTEE_ENTITIES_DRAWN),
];

/// Which windows the stages before one have opened, by giving their guarantees: `ran.0[window as usize]`.
#[derive(Clone, Copy)]
struct Ran([bool; 5]);

impl Ran {
    /// The windows `given` opens: the first always.
    fn after(given: &Given) -> Self {
        let mut ran = Ran([false; 5]);
        ran.0[Window::BeforeFiles as usize] = true;
        for (window, guarantee) in OPENED_BY {
            ran.0[window as usize] = given.has(guarantee);
        }
        ran
    }

    /// The latest window open, where a stage runs.
    fn latest(self) -> Window {
        let open = OPENED_BY.iter().rev().find(|(window, _)| self.0[*window as usize]);
        open.map_or(Window::BeforeFiles, |(window, _)| *window)
    }
}

/// The options a script's `pipeline` receives: the inputs the files stage reads, as the definition gives them.
fn options_json(inputs: &Json) -> Json {
    let given: Map<String, Json> = OPTION_NAMES
        .iter()
        .filter_map(|name| inputs.get(*name).map(|value| ((*name).to_owned(), value.clone())))
        .collect();
    Json::Object(given)
}

/// The stage `composed` names: one of the built-in's own, made by its factory, or the script's, run over the context in
/// `window`.
fn made(composed: Composed, runtime: &Rc<Runtime>, window: Window, ran: Ran) -> Result<Stage> {
    match composed {
        Composed::Builtin { name, options } => builtin(&name, &options),
        Composed::Script { name, run, .. } => {
            let runtime = Rc::clone(runtime);
            let stage = name.clone();
            Ok(Stage::new(&name, move |statistics| {
                let mut paths = Paths::of(&statistics.files, &statistics.counted);
                let result = {
                    let mut host = Host {
                        files: &mut statistics.files,
                        counted: &mut statistics.counted,
                        languages: &mut statistics.languages,
                        paths: &mut paths,
                        runtime: &runtime,
                        stage: &stage,
                        window,
                        ran,
                    };
                    runtime.run_stage(&stage, &run, CountsContext, &mut host)
                };
                paths.compact(&mut statistics.files, &mut statistics.counted);
                result
            }))
        }
    }
}

/// The built-in's own stage `name`, made by its factory from `given`, its part of the options.
fn builtin(name: &str, given: &Json) -> Result<Stage> {
    Ok(match name {
        STAGE_FILES => files(Options::read(given)?),
        STAGE_COUNTS => counts(),
        STAGE_LANGUAGES => languages(),
        STAGE_ENTITIES => entities(),
        _ => bail!("code-statistics has no stage named {name}"),
    })
}

/// The files stage a factory makes from `given`, read and checked as the definition's inputs of the same names are,
/// so a factory fails as the definition would.
fn files_stage<'v>(heap: Heap<'v>, given: Json) -> Result<Value<'v>> {
    Options::read(&given)?;
    Ok(builtin_stage(heap, STAGE_FILES, given))
}

/// The members of `counts`: the stage names, a factory for each stage, and `defaults`.
#[starlark_module]
fn counts_module(builder: &mut GlobalsBuilder) {
    const FILES: &str = STAGE_FILES;
    const COUNTS: &str = STAGE_COUNTS;
    const LANGUAGES: &str = STAGE_LANGUAGES;
    const ENTITIES: &str = STAGE_ENTITIES;
    /// The major version of the script surface this CLI offers.
    const VERSION: i32 = SCRIPT_VERSION as i32;

    /// The built-in's pipeline: its stages in order, the files stage given `options`.
    fn defaults<'v>(options: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let options = options_json(&to_json(options, "options")?);
        let stages = vec![
            files_stage(heap, options)?,
            builtin_stage(heap, STAGE_COUNTS, json!({})),
            builtin_stage(heap, STAGE_LANGUAGES, json!({})),
            builtin_stage(heap, STAGE_ENTITIES, json!({})),
        ];
        Ok(new_pipeline(heap, stages))
    }

    /// The files stage: the revision's files to count, as the definition's inputs of the same names select them
    /// (`default_excludes` is `defaultExcludes`), each with its language and whether it's a test.
    fn files<'v>(
        #[starlark(require = named, default = NoneOr::None)] include: NoneOr<Value<'v>>,
        #[starlark(require = named, default = NoneOr::None)] exclude: NoneOr<Value<'v>>,
        #[starlark(require = named, default = NoneOr::None)] default_excludes: NoneOr<Value<'v>>,
        #[starlark(require = named, default = NoneOr::None)] languages: NoneOr<Value<'v>>,
        #[starlark(require = named, default = NoneOr::None)] tests: NoneOr<Value<'v>>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        let mut given = Map::new();
        for (name, value) in [
            ("include", include),
            ("exclude", exclude),
            ("defaultExcludes", default_excludes),
            ("languages", languages),
            ("tests", tests),
        ] {
            if let Some(value) = value.into_option() {
                given.insert(name.to_owned(), to_json(value, &format!("files's {name}"))?);
            }
        }
        files_stage(heap, Json::Object(given))
    }

    /// The counts stage: each file read and counted.
    fn counts<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_COUNTS, json!({})))
    }

    /// The languages stage: each file's counts added to its group's.
    fn languages<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_LANGUAGES, json!({})))
    }

    /// The entities stage: an entity for each language.
    fn entities<'v>(heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        Ok(builtin_stage(heap, STAGE_ENTITIES, json!({})))
    }
}

/// What a script's stage reads and changes through its context: the files, their counts and the languages, where the
/// stage runs, and the run it's part of. The evaluator holds it while the stage runs, and the context's methods reach
/// it there.
#[derive(ProvidesStaticType)]
struct Host<'a> {
    files: &'a mut Vec<File>,
    counted: &'a mut Vec<Counted>,
    languages: &'a mut BTreeMap<String, Tally>,
    paths: &'a mut Paths,
    runtime: &'a Runtime,
    stage: &'a str,
    window: Window,
    ran: Ran,
}

/// Where each file is, in the files and in those counted, as a stage starts, and those it has left out: each method
/// finds a file at once, and the files are compacted once the stage ends, so a convention over every file of a large
/// repository takes time in proportion to it.
#[derive(Default)]
struct Paths {
    files: HashMap<String, usize>,
    counted: HashMap<String, usize>,
    removed: HashSet<String>,
}

impl Paths {
    fn of(files: &[File], counted: &[Counted]) -> Self {
        let at = |paths: &mut dyn Iterator<Item = &String>| paths.cloned().enumerate().map(|(at, path)| (path, at)).collect();
        Paths {
            files: at(&mut files.iter().map(|file| &file.path)),
            counted: at(&mut counted.iter().map(|counted| &counted.path)),
            removed: HashSet::new(),
        }
    }

    /// Where the file at `path` is in the files, unless the stage left it out.
    fn file(&self, path: &str) -> Option<usize> {
        self.files.get(path).copied().filter(|_| !self.removed.contains(path))
    }

    /// Where the file at `path` is in those counted, unless the stage left it out.
    fn counted(&self, path: &str) -> Option<usize> {
        self.counted.get(path).copied().filter(|_| !self.removed.contains(path))
    }

    /// Whether the stage left out the file at `path`.
    fn removed(&self, path: &str) -> bool {
        self.removed.contains(path)
    }

    /// `files` and `counted` without those the stage left out.
    fn compact(&self, files: &mut Vec<File>, counted: &mut Vec<Counted>) {
        if !self.removed.is_empty() {
            files.retain(|file| !self.removed.contains(&file.path));
            counted.retain(|counted| !self.removed.contains(&counted.path));
        }
    }
}

/// The context a script's stage function receives: its methods read and change the files, counts and languages.
#[derive(Debug, ProvidesStaticType, NoSerialize, allocative::Allocative, StarlarkPagablePanic)]
struct CountsContext;

starlark_simple_value!(CountsContext);

impl Display for CountsContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "counts.context")
    }
}

#[starlark_value(type = "counts.context")]
impl<'v> StarlarkValue<'v> for CountsContext {
    fn get_methods() -> Option<&'static Methods> {
        starlark::methods_static!(METHODS = context_methods);
        Some(METHODS.methods())
    }
}

/// The run's host, which the evaluator holds while a stage runs.
fn host<'a, 'e>(eval: &'a mut Evaluator<'_, '_, 'e>) -> anyhow::Result<&'a mut Host<'e>> {
    eval.extra_mut
        .as_deref_mut()
        .and_then(|extra| extra.downcast_mut::<Host<'e>>())
        .ok_or_else(|| anyhow!("The context is only usable while its stage runs"))
}

/// The host, for a method that reads what the built-in's stage before `from` makes: a stage before it has nothing to
/// read yet.
fn after<'a, 'e>(eval: &'a mut Evaluator<'_, '_, 'e>, from: Window) -> anyhow::Result<&'a mut Host<'e>> {
    let host = host(eval)?;
    if !host.ran.0[from as usize] {
        bail!("{}: put this stage after it", made_by(from));
    }
    Ok(host)
}

/// The host, for the method `method`, which changes what the built-in's stage before `from` makes and the stage after
/// `until` reads: a stage after that one would change nothing it reads.
fn writable<'a, 'e>(eval: &'a mut Evaluator<'_, '_, 'e>, method: &str, from: Window, until: Window) -> anyhow::Result<&'a mut Host<'e>> {
    let host = after(eval, from)?;
    if host.window > until {
        bail!(
            "{method} changes what {} reads, and it has run already: put this stage before it",
            read_by(until)
        );
    }
    Ok(host)
}

/// What the built-in's stage that opens `window` makes, and the guarantee it gives, said to a stage before it.
fn made_by(window: Window) -> String {
    match window {
        Window::BeforeFiles | Window::Files => {
            format!("The files are selected by {STAGE_FILES}, which gives {GUARANTEE_FILES_SELECTED}")
        }
        Window::Counted => format!("The files are counted by {STAGE_COUNTS}, which gives {GUARANTEE_FILES_COUNTED}"),
        Window::Languages | Window::Drawn => {
            format!("The languages are added up by {STAGE_LANGUAGES}, which gives {GUARANTEE_LANGUAGES_ADDED_UP}")
        }
    }
}

/// The built-in's stage that reads what a stage in `window` changes.
fn read_by(window: Window) -> &'static str {
    match window {
        Window::BeforeFiles | Window::Files => STAGE_COUNTS,
        Window::Counted => STAGE_LANGUAGES,
        Window::Languages | Window::Drawn => STAGE_ENTITIES,
    }
}

/// A file as a script reads it (a copy): its `path`, its `language` and whether it's a `test`.
fn readable_file(file: &File) -> Json {
    json!({"path": file.path, "language": file.language.name(), "test": file.test})
}

/// A counted file as a script reads it (a copy): its `path`, the `language` it counts toward, whether it's a `test`,
/// its `code`, `comment` and `blank` lines, all its `lines` and its `bytes`.
fn readable_counted(counted: &Counted) -> Json {
    json!({"path": counted.path, "language": counted.language, "test": counted.test, "code": counted.lines.code,
        "comment": counted.lines.comment, "blank": counted.lines.blank, "lines": counted.lines.total(),
        "bytes": counted.bytes})
}

/// A language's counts as a script reads them (a copy): its name (`language`), as the entities stage draws them.
fn readable_language(language: &str, tally: &Tally) -> Json {
    json!({"language": language, "files": tally.all.files, "code": tally.all.code, "comment": tally.all.comment,
        "blank": tally.all.blank, "lines": tally.all.lines(), "bytes": tally.bytes, "testFiles": tally.tests.files,
        "testCode": tally.tests.code, "testComment": tally.tests.comment, "testBlank": tally.tests.blank,
        "testLines": tally.tests.lines()})
}

/// Where the file at `path` the files stage selected is, or a failure saying it selected none there (or the stage
/// left it out).
fn selected(host: &Host, path: &str) -> anyhow::Result<usize> {
    host.paths
        .file(path)
        .ok_or_else(|| anyhow!("{STAGE_FILES} selected no file {path:?}"))
}

#[starlark_module]
fn context_methods(builder: &mut MethodsBuilder) {
    /// The files to count, in path order, as dicts (copies).
    fn files<'v>(#[starlark(this)] _this: Value<'v>, eval: &mut Evaluator<'v, '_, '_>) -> anyhow::Result<Value<'v>> {
        let heap = eval.heap();
        let host = after(eval, Window::Files)?;
        let files = host
            .files
            .iter()
            .filter(|file| !host.paths.removed(&file.path))
            .map(|file| literal_to_starlark(heap, &readable_file(file)));
        Ok(heap.alloc(AllocList(files.collect::<Vec<_>>())))
    }

    /// Each file counted, in path order, as dicts (copies).
    fn counted<'v>(#[starlark(this)] _this: Value<'v>, eval: &mut Evaluator<'v, '_, '_>) -> anyhow::Result<Value<'v>> {
        let heap = eval.heap();
        let host = after(eval, Window::Counted)?;
        let counted = host
            .counted
            .iter()
            .filter(|counted| !host.paths.removed(&counted.path))
            .map(|counted| literal_to_starlark(heap, &readable_counted(counted)));
        Ok(heap.alloc(AllocList(counted.collect::<Vec<_>>())))
    }

    /// Each language's counts, in name order, as dicts (copies), with the values the stages gave it (`data`).
    fn languages<'v>(#[starlark(this)] _this: Value<'v>, eval: &mut Evaluator<'v, '_, '_>) -> anyhow::Result<Value<'v>> {
        let heap = eval.heap();
        let host = after(eval, Window::Languages)?;
        let languages = host.languages.iter().map(|(language, tally)| {
            let mut view = parsed(&readable_language(language, tally));
            view["data"] = Json::Object(tally.data.clone());
            to_starlark(heap, &view)
        });
        Ok(heap.alloc(AllocList(languages.collect::<Vec<_>>())))
    }

    /// Leaves out the file at `path`: it isn't counted, or added up.
    fn remove<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] path: &str,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let host = writable(eval, "remove", Window::Files, Window::Counted)?;
        selected(host, path)?;
        host.paths.removed.insert(path.to_owned());
        Ok(NoneType)
    }

    /// Classifies the file at `path` as a test (`test = True`) or not: its lines count toward its language's tests.
    fn classify<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] path: &str,
        #[starlark(require = named)] test: bool,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let host = writable(eval, "classify", Window::Files, Window::Counted)?;
        let at = selected(host, path)?;
        host.files[at].test = test;
        if let Some(at) = host.paths.counted(path) {
            host.counted[at].test = test;
        }
        Ok(NoneType)
    }

    /// Counts the file at `path` toward the group `language` instead of its language, such as `"Generated Go"`: the
    /// group is drawn as a language of its own.
    fn group<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] path: &str,
        #[starlark(require = pos)] language: &str,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        if language.trim().is_empty() {
            bail!("A group's name is a nonempty string, such as \"Generated Go\"");
        }
        let host = writable(eval, "group", Window::Counted, Window::Counted)?;
        let at = host
            .paths
            .counted(path)
            .ok_or_else(|| anyhow!("{STAGE_COUNTS} counted no file {path:?}"))?;
        host.counted[at].language = language.to_owned();
        Ok(NoneType)
    }

    /// Sets the value `name` of the language `language` (its entity's `data[name]`): a string, number, bool or `None`.
    /// What the entities stage draws from the counts, such as its `code`, isn't a script's to set.
    fn value<'v>(
        #[starlark(this)] _this: Value<'v>,
        #[starlark(require = pos)] language: &str,
        #[starlark(require = pos)] name: &str,
        #[starlark(require = pos)] value: Value<'v>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let value = to_data(value, "a value")?;
        if value.is_array() || value.is_object() {
            bail!("A language's value is a string, number, bool or None, not a list or dict");
        } else if name.is_empty() {
            bail!("A value's name is a nonempty string, such as \"generatedCode\"");
        } else if DRAWN_VALUES.contains(&name) {
            bail!("{name:?} is a value {STAGE_ENTITIES} draws from the counts: name the script's own, such as \"owner\"");
        }
        let host = writable(eval, "value", Window::Languages, Window::Languages)?;
        let tally = host
            .languages
            .get_mut(language)
            .ok_or_else(|| anyhow!("{STAGE_LANGUAGES} added up no language {language:?}"))?;
        tally.data.insert(name.to_owned(), value);
        Ok(NoneType)
    }

    /// Reports `message` as one of the extraction's warnings, at the file `at` names when it's one the files stage
    /// selected, or else at the script's line.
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
            Some(path) => {
                selected(host, path)?;
                warning = warning.at(path, None);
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

#[cfg(test)]
mod tests;
