//! The values a script composes: a stage, named, that runs a script function or is one of the built-in's own; and a
//! pipeline of them, with `before`, `after`, `replace` and `without` as the SDKs have them.

use crate::convert::literal_to_starlark;
use crate::guarantees::{Declarations, Declared, guarantee_value, stand_in};
use allocative::Allocative;
use anyhow::{Result, anyhow, bail};
use projections_extractor_sdk::pipeline::{self, Plain};
use starlark::any::ProvidesStaticType;
use starlark::coerce::Coerce;
use starlark::environment::{GlobalsBuilder, Methods, MethodsBuilder};
use starlark::eval::Evaluator;
use starlark::starlark_module;
use starlark::values::list::UnpackList;
use starlark::values::tuple::UnpackTuple;
use starlark::values::{Freeze, Heap, NoSerialize, StarlarkPagablePanic, StarlarkValue, Trace, Value, ValueLike, starlark_value};
use starlark::{starlark_complex_value, starlark_simple_value};
use std::fmt::{self, Display};

/// One of the built-in's own stages, as its factory made it: the stage's name and the options the factory took, as
/// JSON. The extractor makes the stage itself from them when the pipeline runs.
#[derive(Debug, Clone, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
pub struct BuiltinStage {
    #[allocative(skip)]
    pub options: serde_json::Value,
}

starlark_simple_value!(BuiltinStage);

impl Display for BuiltinStage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "builtin")
    }
}

#[starlark_value(type = "builtin_stage")]
impl<'v> StarlarkValue<'v> for BuiltinStage {}

/// A named stage: `run` is the script's function it calls with the stage's context, or a [`BuiltinStage`]. A script's
/// stage gives and needs the guarantees it declares, by value; a built-in's, those its binding declares for it.
#[derive(Clone, Debug, Coerce, Trace, Freeze, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
#[repr(C)]
pub struct StageGen<V> {
    pub name: String,
    pub run: V,
    pub gives: Vec<String>,
    pub needs: Vec<String>,
}

starlark_complex_value!(pub Stage);

impl<V> Display for StageGen<V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "stage({:?})", self.name)
    }
}

#[starlark_value(type = "stage")]
impl<'v, V: ValueLike<'v>> StarlarkValue<'v> for StageGen<V>
where
    Self: ProvidesStaticType<'v>,
{
    fn get_attr(&self, attribute: &str, heap: Heap<'v>) -> Option<Value<'v>> {
        match attribute {
            "name" => Some(heap.alloc(self.name.as_str())),
            "gives" => Some(heap.alloc(self.gives.clone())),
            "needs" => Some(heap.alloc(self.needs.clone())),
            _ => None,
        }
    }

    fn dir_attr(&self) -> Vec<String> {
        ["name", "gives", "needs"].map(str::to_owned).to_vec()
    }
}

/// The stages of a pipeline, in the order they run: each a [`Stage`].
#[derive(Clone, Debug, Coerce, Trace, Freeze, ProvidesStaticType, NoSerialize, Allocative, StarlarkPagablePanic)]
#[repr(C)]
pub struct PipelineGen<V> {
    pub stages: Vec<V>,
}

starlark_complex_value!(pub Pipeline);

impl<'v, V: ValueLike<'v>> Display for PipelineGen<V> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "pipeline({})", self.names().join(", "))
    }
}

impl<'v, V: ValueLike<'v>> PipelineGen<V> {
    /// Its stages' names, in order.
    pub fn names(&self) -> Vec<String> {
        self.stages.iter().filter_map(|stage| stage_name(stage.to_value())).collect()
    }
}

starlark::methods_static!(PIPELINE_METHODS = pipeline_methods);

#[starlark_value(type = "pipeline")]
impl<'v, V: ValueLike<'v>> StarlarkValue<'v> for PipelineGen<V>
where
    Self: ProvidesStaticType<'v>,
{
    fn get_methods() -> Option<&'static Methods> {
        Some(PIPELINE_METHODS.methods())
    }
}

/// The name of the stage `value`, when it's one.
pub fn stage_name(value: Value<'_>) -> Option<String> {
    Stage::from_value(value).map(|stage| stage.name.clone())
}

/// A stage named `name` that runs `run`, giving and needing the guarantees of the values `gives` and `needs`, checking
/// each.
fn new_stage<'v>(heap: Heap<'v>, name: &str, run: Value<'v>, gives: &[&str], needs: &[&str]) -> Result<Value<'v>> {
    if name.is_empty() || name.contains('\0') {
        bail!("A stage's name is a nonempty string without NULs, such as \"acme/house-rules\"");
    }
    let values = |values: &[&str]| values.iter().map(|value| guarantee_value(value)).collect::<Result<Vec<_>>>();
    Ok(heap.alloc(StageGen {
        name: name.to_owned(),
        run,
        gives: values(gives)?,
        needs: values(needs)?,
    }))
}

/// The built-in's own stage `name`, made with `options` (its factory's arguments, as JSON).
pub fn builtin_stage<'v>(heap: Heap<'v>, name: &str, options: serde_json::Value) -> Value<'v> {
    let run = heap.alloc(BuiltinStage { options });
    heap.alloc(StageGen {
        name: name.to_owned(),
        run,
        gives: Vec::new(),
        needs: Vec::new(),
    })
}

/// A pipeline of `stages`, in order.
pub fn new_pipeline<'v>(heap: Heap<'v>, stages: Vec<Value<'v>>) -> Value<'v> {
    heap.alloc(PipelineGen { stages })
}

/// `stages` as stages, failing on any value that isn't one.
fn checked<'v>(stages: &[Value<'v>]) -> Result<Vec<Value<'v>>> {
    for value in stages {
        if Stage::from_value(*value).is_none() {
            bail!(
                "Expected a stage, made with stage(name, run) or one of the extractor's stage factories, but got {} ({})",
                value.to_repr(),
                value.get_type()
            );
        }
    }
    Ok(stages.to_vec())
}

/// What the stage `value` declares: a script's stage, what it says; one of the built-in's, what the binding says of it.
pub fn declared(value: Value<'_>, declarations: &Declarations) -> Declared {
    match Stage::from_value(value) {
        Some(stage) if stage.run.downcast_ref::<BuiltinStage>().is_some() => declarations.of(&stage.name),
        Some(stage) => Declared {
            stage: stage.name.clone(),
            gives: stage.gives.clone(),
            needs: stage.needs.clone(),
        },
        None => Declared::default(),
    }
}

/// `this` recomposed by `edit`, which the SDK's own pipeline does on stand-ins of the same names, giving the same
/// guarantees, so a script's pipeline fails, in the SDK's words, exactly where a Rust or TypeScript one would: on a
/// name it lacks, a name it would have twice, or a replacement that drops a guarantee the stage it replaces gave.
/// What each stage needs is checked once the pipeline is complete, so the order of its operations doesn't matter.
/// `added` are the stages `edit` brings in, and `eval` holds what the built-in's stages declare.
fn recompose<'v>(
    eval: &Evaluator<'v, '_, '_>,
    this: &PipelineGen<Value<'v>>,
    added: &[Value<'v>],
    edit: impl FnOnce(pipeline::Pipeline<Plain<()>>, Vec<pipeline::Stage<Plain<()>>>) -> pipeline::Pipeline<Plain<()>>,
) -> Result<Value<'v>> {
    let added = checked(added)?;
    let none = Declarations::default();
    let declarations = eval.extra.and_then(|extra| extra.downcast_ref::<Declarations>()).unwrap_or(&none);
    let stand_ins = |values: &[Value<'v>]| -> Result<Vec<_>> {
        values
            .iter()
            .map(|value| stand_in(&declared(*value, declarations), false))
            .collect()
    };
    let before = pipeline::Pipeline::from(stand_ins(&this.stages)?);
    let after = edit(before, stand_ins(&added)?);
    after.check()?;
    let stages = after
        .names()
        .into_iter()
        .map(|name| {
            this.stages
                .iter()
                .chain(added.iter())
                .rev()
                .find(|stage| stage_name(**stage).as_deref() == Some(name))
                .copied()
                .ok_or_else(|| anyhow!("no stage is named {name}"))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(new_pipeline(eval.heap(), stages))
}

/// The pipeline `this`, as its methods take it.
fn unpack<'v>(this: Value<'v>) -> Result<&'v PipelineGen<Value<'v>>> {
    Pipeline::from_value(this).ok_or_else(|| anyhow!("Expected a pipeline"))
}

#[starlark_module]
fn pipeline_methods(builder: &mut MethodsBuilder) {
    /// These stages with `stages` inserted before the one named `name`.
    fn before<'v>(
        this: Value<'v>,
        name: &str,
        #[starlark(args)] stages: UnpackTuple<Value<'v>>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        recompose(eval, unpack(this)?, &stages.items, |pipeline, added| pipeline.before(name, added))
    }

    /// These stages with `stages` inserted after the one named `name`.
    fn after<'v>(
        this: Value<'v>,
        name: &str,
        #[starlark(args)] stages: UnpackTuple<Value<'v>>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<Value<'v>> {
        recompose(eval, unpack(this)?, &stages.items, |pipeline, added| pipeline.after(name, added))
    }

    /// These stages with the one named `name` replaced by `stage`.
    fn replace<'v>(this: Value<'v>, name: &str, stage: Value<'v>, eval: &mut Evaluator<'v, '_, '_>) -> anyhow::Result<Value<'v>> {
        recompose(eval, unpack(this)?, &[stage], |pipeline, mut added| {
            pipeline.replace(name, added.remove(0))
        })
    }

    /// These stages without the one named `name`.
    fn without<'v>(this: Value<'v>, name: &str, eval: &mut Evaluator<'v, '_, '_>) -> anyhow::Result<Value<'v>> {
        recompose(eval, unpack(this)?, &[], |pipeline, _| pipeline.without(name))
    }

    /// The stages' names, in the order they run.
    fn names<'v>(this: Value<'v>, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let names = serde_json::json!(unpack(this)?.names());
        Ok(literal_to_starlark(heap, &names))
    }
}

/// `@projections/sdk/extractor`'s globals: `stage` and `guarantee`.
#[starlark_module]
pub(crate) fn sdk_globals(builder: &mut GlobalsBuilder) {
    /// A stage named `name` (a stable, namespaced string, such as `"acme/house-rules"`) that calls `run` with the
    /// stage's context. It `needs` guarantees an earlier stage gives, and `gives` ones later stages may need (decision
    /// 0231): each a guarantee's value, such as an extractor's `GUARANTEES` has or `guarantee` makes.
    fn stage<'v>(
        name: &str,
        run: Value<'v>,
        #[starlark(require = named, default = UnpackList::default())] needs: UnpackList<&str>,
        #[starlark(require = named, default = UnpackList::default())] gives: UnpackList<&str>,
        heap: Heap<'v>,
    ) -> anyhow::Result<Value<'v>> {
        if run.get_type() != "function" {
            bail!(
                "stage({name:?}, run) takes a function that receives the stage's context, but got {}",
                run.get_type()
            );
        }
        new_stage(heap, name, run, &gives.items, &needs.items)
    }

    /// The guarantee `name` of `extractor` (a namespace of the script's own, such as `"acme"`), each lowercase words
    /// joined by hyphens: its value, `<extractor>/guarantee/<name>`, which a stage gives or needs.
    fn guarantee<'v>(extractor: &str, name: &str, heap: Heap<'v>) -> anyhow::Result<Value<'v>> {
        let guarantee = pipeline::Guarantee::<Plain<()>>::try_new(extractor, name)?;
        Ok(heap.alloc(guarantee.value()))
    }
}
