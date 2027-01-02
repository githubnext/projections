//! What a script's stages need and give (decision 0231): the guarantees a built-in's stages declare, which a script's
//! `replace` keeps and its stages may need, and the stages a binding makes from a composition, each told what the
//! stages before it gave.

use crate::failure::stage_failure;
use crate::script::{Composed, Runtime};
use anyhow::{Result, anyhow};
use projections_extractor_sdk::Failed;
use projections_extractor_sdk::pipeline::{self, Guarantee, Plain, State};
use starlark::environment::GlobalsBuilder;
use std::cell::RefCell;
use std::collections::HashSet;

/// The namespace of a module's guarantees: `workspace.GUARANTEES.GRAPH_DRAWN`.
const GUARANTEES: &str = "GUARANTEES";

/// What one of a built-in's stages declares: the guarantees it gives and needs, by value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Declared {
    pub stage: String,
    pub gives: Vec<String>,
    pub needs: Vec<String>,
}

/// What each stage of `pipeline` declares, in order: a binding's [`Binding::declarations`](crate::Binding), from its
/// built-in's own stages, so a script's composition checks what they need and give.
pub fn declared_by<S: State>(pipeline: &pipeline::Pipeline<S>) -> Vec<Declared> {
    pipeline
        .0
        .iter()
        .map(|stage| Declared {
            stage: stage.name.clone(),
            gives: stage.given().map(str::to_owned).collect(),
            needs: stage.needed().map(str::to_owned).collect(),
        })
        .collect()
}

thread_local! {
    /// What the built-in's stages declare while a script composes its pipeline: so each of its stages a module makes
    /// gives and needs what the built-in's does, as a script reads it and its composition checks it.
    static DECLARATIONS: RefCell<Vec<Declared>> = const { RefCell::new(Vec::new()) };
}

/// While it lives, the built-in's stages declare what a binding says they do; then what they declared before.
pub(crate) struct Declaring(Vec<Declared>);

impl Declaring {
    /// The built-in's stages declare `declarations` until the value this returns is dropped.
    pub(crate) fn new(declarations: Vec<Declared>) -> Self {
        Declaring(DECLARATIONS.replace(declarations))
    }
}

impl Drop for Declaring {
    fn drop(&mut self) {
        DECLARATIONS.set(std::mem::take(&mut self.0));
    }
}

/// What the built-in's stage `name` declares while a script composes: nothing, when it declares nothing.
pub(crate) fn declared_for(name: &str) -> Declared {
    let found = DECLARATIONS.with_borrow(|declarations| declarations.iter().find(|declared| declared.stage == name).cloned());
    found.unwrap_or_else(|| Declared {
        stage: name.to_owned(),
        ..Declared::default()
    })
}

/// `value`, a guarantee's value (`<extractor>/guarantee/<name>`), checked as the SDKs check the guarantee they make.
pub fn guarantee_value(value: &str) -> Result<String> {
    let guarantee = Guarantee::<Plain<()>>::try_from_value(value).map_err(|error| {
        anyhow!("{error:#}: a stage gives and needs the values an extractor's `{GUARANTEES}` has, or guarantee(\"acme\", \"rules-applied\") makes")
    })?;
    Ok(guarantee.value().to_owned())
}

/// Adds the module's guarantees, by the name a script reads each by and its value, as `GUARANTEES`: so a script's stage
/// needs `workspace.GUARANTEES.GRAPH_DRAWN`.
pub fn export_guarantees(builder: &mut GlobalsBuilder, guarantees: &[(&str, &str)]) {
    builder.namespace(GUARANTEES, |namespace| {
        for (name, value) in guarantees {
            namespace.set(name, *value);
        }
    });
}

/// A stand-in for the stage `declared`, which runs nothing, for a composition's check: with what it needs only when
/// `needs` says so, so an operation that adds a stage before the one that gives its need doesn't fail the composition
/// before it's complete.
pub fn stand_in(declared: &Declared, needs: bool) -> Result<pipeline::Stage<Plain<()>>> {
    let mut stage = pipeline::Stage::<Plain<()>>::new(&declared.stage, |_| Ok(()));
    for value in &declared.gives {
        stage = stage.gives(&unchecked(value)?);
    }
    for value in declared.needs.iter().filter(|_| needs) {
        stage = stage.needs(&unchecked(value)?);
    }
    Ok(stage)
}

/// The guarantee whose value is `value`, without a check.
fn unchecked<S: State>(value: &str) -> Result<Guarantee<S>> {
    Guarantee::try_from_value(value)
}

/// The guarantees the stages before one gave, which say what it can read and change.
#[derive(Debug, Default)]
pub struct Given(HashSet<String>);

impl Given {
    /// Whether a stage before this one gave the guarantee whose value is `value`.
    pub fn has(&self, value: &str) -> bool {
        self.0.contains(value)
    }
}

/// The stages a binding makes from a script's composition: each by `make`, told what the stages before it gave, so a
/// stage's window follows the guarantees given before it rather than the names of the stages that ran. A script's
/// stage gives and needs what it declares: a guarantee of the built-in's, each of `known` of its value, with its check, so a script's
/// stage that gives it, in place of the built-in's or not, is checked as the built-in's is.
pub fn make_stages<S: State + 'static>(
    stages: Vec<Composed>,
    runtime: &Runtime,
    known: &[Guarantee<S>],
    mut make: impl FnMut(Composed, &Given) -> Result<pipeline::Stage<S>>,
) -> Result<Vec<pipeline::Stage<S>>> {
    let mut given = Given::default();
    let mut made = Vec::with_capacity(stages.len());
    for composed in stages {
        let declared = match &composed {
            Composed::Script { gives, needs, .. } => Some((gives.clone(), needs.clone())),
            Composed::Builtin { .. } => None,
        };
        let mut stage = make(composed, &given)?;
        if let Some((gives, needs)) = declared {
            for value in &gives {
                let of_value: Vec<&Guarantee<S>> = known.iter().filter(|guarantee| guarantee.value() == value).collect();
                if of_value.is_empty() {
                    stage = stage.gives(&unchecked(value)?);
                }
                for guarantee in of_value {
                    stage = stage.gives(guarantee);
                }
            }
            for value in &needs {
                stage = stage.needs(&unchecked(value)?);
            }
            stage = reported(stage, runtime.path())?;
        }
        given.0.extend(stage.given().map(str::to_owned));
        made.push(stage);
    }
    Ok(made)
}

/// `stage`, a script's, whose failure once its function has run (a guarantee it gives that doesn't hold) is the script's
/// failure in it, with a `script/runtime` diagnostic; one its function reported already stays as it is. It gives and
/// needs what `stage` does, whose own checks run.
fn reported<S: State + 'static>(stage: pipeline::Stage<S>, path: &str) -> Result<pipeline::Stage<S>> {
    let name = stage.name.clone();
    let gives: Vec<String> = stage.given().map(str::to_owned).collect();
    let needs: Vec<String> = stage.needed().map(str::to_owned).collect();
    let (path, failing) = (path.to_owned(), name.clone());
    let mut wrapped = pipeline::Stage::<S>::new(&name, move |state| {
        stage.run(state).map_err(|error| {
            if error.is::<Failed>() {
                error
            } else {
                stage_failure(format!("{error:#}"), &path, &failing)
            }
        })
    });
    for value in &gives {
        wrapped = wrapped.gives(&unchecked(value)?);
    }
    for value in &needs {
        wrapped = wrapped.needs(&unchecked(value)?);
    }
    Ok(wrapped)
}
