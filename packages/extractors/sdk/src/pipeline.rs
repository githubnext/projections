//! Pipelines: the named stages a composable built-in runs over its state, and the operations an extension composes them
//! with ([the stage contract](https://github.com/githubnext/projections/blob/main/docs/design/extractor-stages.md)). A
//! library names its state's [`State`] family and its `defaults()`; an extension is the defaults with stages of its own
//! put before or after a named one, one replaced or one removed. A state that borrows (the extractor's context, say)
//! is a family over that borrow, so one composition runs over any of them:
//!
//! ```
//! use projections_extractor_sdk::pipeline::{self, State};
//!
//! pub struct Database<'c> {
//!     pub files: &'c [String],
//!     pub tables: usize,
//! }
//!
//! /// The family of [`Database`]s, whatever they borrow.
//! pub enum Databases {}
//! impl State for Databases {
//!     type At<'c> = Database<'c>;
//! }
//!
//! pub type Stage = pipeline::Stage<Databases>;
//! pub type Pipeline = pipeline::Pipeline<Databases>;
//!
//! pub fn defaults() -> Pipeline {
//!     Pipeline::from(vec![Stage::new("tables", |database| {
//!         database.tables = database.files.len();
//!         Ok(())
//!     })])
//! }
//! ```
//!
//! A state that borrows nothing is [`Plain`]: `pipeline::Pipeline<Plain<Schema>>`.
//!
//! The state is the pipeline's context, as other languages' SDKs call it (TypeScript's and Go's `Context`). Here it is
//! each library's own type, and [`State`] names its family: `Context` is already this crate's extractor context
//! ([`Context`](crate::Context)), which a library's state usually borrows.
//!
//! A composition that names a stage it doesn't have, or has two stages with one name, fails when it is checked or run,
//! before any stage runs, with the first such failure: so an earlier stage's error can't hide it.
//!
//! A stage names the facts it writes ([`Stage::with_facts`]); [`Pipeline::run`] returns those of the stages that ran,
//! which [`fluency::state`](crate::fluency::state) turns into the extraction's `fluency` and `unrecorded`
//! ([fluency](https://github.com/githubnext/projections/blob/main/docs/contracts/fluency.md)).

use crate::contract::messages;
use crate::fluency::FactPath;
use crate::say::say;
use anyhow::{Result, bail};
use std::marker::PhantomData;

/// The states a composition's stages run over: one type for each lifetime its state borrows for (`At<'c>`), so a
/// stage written once runs over the state of any run.
pub trait State {
    /// The state, borrowing for `'c`.
    type At<'c>;
}

/// The family of a state that borrows nothing: `T` itself.
pub struct Plain<T>(PhantomData<T>);

impl<T> State for Plain<T> {
    type At<'c> = T;
}

/// How a stage runs over the state, whatever it borrows.
type Run<S> = dyn for<'c> Fn(&mut <S as State>::At<'c>) -> Result<()>;

/// One named step of a pipeline.
pub struct Stage<S: State> {
    pub name: String,
    /// The facts it writes, each its path under `data`, such as `["contract", "sealed"]`: once it runs, the extraction
    /// knows them. A fact no stage that ran records is stated `unrecorded`.
    pub facts: Vec<FactPath>,
    run: Box<Run<S>>,
    /// What's wrong with the composition, for the stage that reports it, which no name finds.
    failure: Option<String>,
}

impl<S: State> Stage<S> {
    /// A stage named `name` that runs `run`. Name it through the library's alias (`Stage::new`), which fixes the state,
    /// so a closure's parameter needs no type.
    pub fn new(name: &str, run: impl for<'c> Fn(&mut S::At<'c>) -> Result<()> + 'static) -> Self {
        Stage {
            name: name.to_owned(),
            facts: Vec::new(),
            run: Box::new(run),
            failure: None,
        }
    }

    /// This stage, recording that it writes `facts` when it runs: `.with_facts(&[&["contract"], &["contract", "sealed"]])`.
    pub fn with_facts(mut self, facts: &[&[&str]]) -> Self {
        self.facts = facts
            .iter()
            .map(|path| path.iter().map(|key| (*key).to_owned()).collect())
            .collect();
        self
    }

    /// Runs it over `state`. Its failure is the extraction's, as it is: an option that isn't valid says so.
    pub fn run(&self, state: &mut S::At<'_>) -> Result<()> {
        (self.run)(state)
    }
}

/// An ordered list of stages that share a context. Its stages are public; [`Pipeline::check`] still
/// finds two stages with one name among them.
pub struct Pipeline<S: State>(pub Vec<Stage<S>>);

impl<S: State> Default for Pipeline<S> {
    fn default() -> Self {
        Pipeline(Vec::new())
    }
}

impl<S: State> From<Vec<Stage<S>>> for Pipeline<S> {
    fn from(pipeline: Vec<Stage<S>>) -> Self {
        Pipeline(pipeline)
    }
}

impl<S: State> Pipeline<S> {
    /// The stages' names, in the order they run.
    pub fn names(&self) -> Vec<&str> {
        self.stages().map(|stage| stage.name.as_str()).collect()
    }

    /// The stages a name can find: not the one that reports what's wrong with the composition.
    fn stages(&self) -> impl Iterator<Item = &Stage<S>> {
        self.0.iter().filter(|stage| stage.failure.is_none())
    }

    fn index(&self, name: &str) -> Option<usize> {
        self.0.iter().position(|stage| stage.failure.is_none() && stage.name == name)
    }

    /// These stages with a stage first that fails the composition, saying `failure`, before any other runs. The first
    /// such failure stands: a later one doesn't replace it.
    fn failing(mut self, failure: String) -> Self {
        if self.0.iter().any(|stage| stage.failure.is_some()) {
            return self;
        }
        let message = failure.clone();
        let stage = Stage::<S>::new("the composition's failure", move |_| bail!("{message}"));
        self.0.insert(
            0,
            Stage {
                failure: Some(failure),
                ..stage
            },
        );
        self
    }

    /// It was to put a stage `place` (before, after, …) one named `name` it lacks.
    fn missing(self, place: &str, name: &str) -> Self {
        let failure = say(
            messages::STAGE_MISSING,
            &[("place", place), ("name", name), ("stages", &self.names().join(", "))],
        );
        self.failing(failure)
    }

    /// These stages, failing if they now have two stages with one name.
    fn unique(self) -> Self {
        match self.duplicate() {
            Some(failure) => self.failing(failure),
            None => self,
        }
    }

    /// What's wrong when two of the stages have one name: the first name a later stage repeats.
    fn duplicate(&self) -> Option<String> {
        let names = self.names();
        let repeated = names.iter().enumerate().find(|(at, name)| names[..*at].contains(name))?.1;
        Some(say(messages::STAGE_DUPLICATE, &[("name", repeated), ("stages", &names.join(", "))]))
    }

    /// Fails, saying what's wrong, when the composition names a stage it doesn't have or has two stages with one name:
    /// an extraction checks it before it reads anything, so no other failure comes first.
    pub fn check(&self) -> Result<()> {
        if let Some(failure) = self.0.iter().find_map(|stage| stage.failure.as_deref()) {
            bail!("{failure}");
        }
        match self.duplicate() {
            Some(failure) => bail!("{failure}"),
            None => Ok(()),
        }
    }

    /// Checks the composition ([`Pipeline::check`]), then runs each stage over `state`, in order. Returns the facts the
    /// stages recorded ([`Stage::facts`]), in the order they ran: what [`fluency::state`](crate::fluency::state) takes.
    pub fn run(&self, state: &mut S::At<'_>) -> Result<Vec<FactPath>> {
        self.check()?;
        let mut recorded = Vec::new();
        for stage in &self.0 {
            stage.run(state)?;
            recorded.extend(stage.facts.iter().cloned());
        }
        Ok(recorded)
    }

    /// These stages with `add` inserted before the one named `name`. Without one, the composition fails when it runs,
    /// naming the stages it has.
    pub fn before(self, name: &str, add: impl IntoIterator<Item = Stage<S>>) -> Self {
        let mut this = self.unique();
        let Some(at) = this.index(name) else {
            return this.missing("before", name);
        };
        this.0.splice(at..at, add);
        this.unique()
    }

    /// These stages with `add` inserted after the one named `name`. Without one, the composition fails when it runs.
    pub fn after(self, name: &str, add: impl IntoIterator<Item = Stage<S>>) -> Self {
        let mut this = self.unique();
        let Some(at) = this.index(name) else {
            return this.missing("after", name);
        };
        this.0.splice(at + 1..at + 1, add);
        this.unique()
    }

    /// These stages with the one named `name` replaced by `with`. Without one, the composition fails when it runs.
    pub fn replace(self, name: &str, with: Stage<S>) -> Self {
        let mut this = self.unique();
        let Some(at) = this.index(name) else {
            return this.missing("in place of", name);
        };
        this.0[at] = with;
        this.unique()
    }

    /// These stages without the one named `name`. Without one, the composition fails when it runs. Two stages with
    /// one name already fail it, whichever this removes.
    pub fn without(self, name: &str) -> Self {
        let mut this = self.unique();
        let Some(at) = this.index(name) else {
            return this.missing("without", name);
        };
        this.0.remove(at);
        this
    }
}
