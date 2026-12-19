//! Passes: the named steps a composable built-in runs over its state, and the operations an extension composes them
//! with ([the pass contract](https://github.com/githubnext/projections/blob/main/docs/design/extractor-passes.md)). A
//! library names its state's [`State`] family and its `defaults()`; an extension is the defaults with passes of its own
//! put before or after a named one, one replaced or one removed. A state that borrows (the extractor's context, say)
//! is a family over that borrow, so one composition runs over any of them:
//!
//! ```
//! use projections_extractor_sdk::passes::{self, State};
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
//! pub type Pass = passes::Pass<Databases>;
//! pub type Passes = passes::Passes<Databases>;
//!
//! pub fn defaults() -> Passes {
//!     Passes::from(vec![Pass::new("tables", |database| {
//!         database.tables = database.files.len();
//!         Ok(())
//!     })])
//! }
//! ```
//!
//! A state that borrows nothing is [`Plain`]: `passes::Passes<Plain<Schema>>`.
//!
//! A composition that names a pass it doesn't have, or has two passes with one name, fails when it is checked or run,
//! before any pass runs, with the first such failure: so an earlier pass's error can't hide it.

use crate::contract::messages;
use crate::say::say;
use anyhow::{Result, bail};
use std::marker::PhantomData;

/// The states a composition's passes run over: one type for each lifetime its state borrows for (`At<'c>`), so a
/// pass written once runs over the state of any run.
pub trait State {
    /// The state, borrowing for `'c`.
    type At<'c>;
}

/// The family of a state that borrows nothing: `T` itself.
pub struct Plain<T>(PhantomData<T>);

impl<T> State for Plain<T> {
    type At<'c> = T;
}

/// How a pass runs over the state, whatever it borrows.
type Run<S> = dyn for<'c> Fn(&mut <S as State>::At<'c>) -> Result<()>;

/// One named step of a composition.
pub struct Pass<S: State> {
    pub name: String,
    run: Box<Run<S>>,
    /// What's wrong with the composition, for the pass that reports it, which no name finds.
    failure: Option<String>,
}

impl<S: State> Pass<S> {
    /// A pass named `name` that runs `run`. Name it through the library's alias (`Pass::new`), which fixes the state,
    /// so a closure's parameter needs no type.
    pub fn new(name: &str, run: impl for<'c> Fn(&mut S::At<'c>) -> Result<()> + 'static) -> Self {
        Pass {
            name: name.to_owned(),
            run: Box::new(run),
            failure: None,
        }
    }

    /// Runs it over `state`. Its failure is the extraction's, as it is: an option that isn't valid says so.
    pub fn run(&self, state: &mut S::At<'_>) -> Result<()> {
        (self.run)(state)
    }
}

/// An ordered composition. Its passes are public, so a library can build one from a list; [`Passes::check`] still
/// finds two passes with one name among them.
pub struct Passes<S: State>(pub Vec<Pass<S>>);

impl<S: State> Default for Passes<S> {
    fn default() -> Self {
        Passes(Vec::new())
    }
}

impl<S: State> From<Vec<Pass<S>>> for Passes<S> {
    fn from(passes: Vec<Pass<S>>) -> Self {
        Passes(passes)
    }
}

impl<S: State> Passes<S> {
    /// The passes' names, in the order they run.
    pub fn names(&self) -> Vec<&str> {
        self.passes().map(|pass| pass.name.as_str()).collect()
    }

    /// The passes a name can find: not the one that reports what's wrong with the composition.
    fn passes(&self) -> impl Iterator<Item = &Pass<S>> {
        self.0.iter().filter(|pass| pass.failure.is_none())
    }

    fn index(&self, name: &str) -> Option<usize> {
        self.0.iter().position(|pass| pass.failure.is_none() && pass.name == name)
    }

    /// These passes with a pass first that fails the composition, saying `failure`, before any other runs. The first
    /// such failure stands: a later one doesn't replace it.
    fn failing(mut self, failure: String) -> Self {
        if self.0.iter().any(|pass| pass.failure.is_some()) {
            return self;
        }
        let message = failure.clone();
        let pass = Pass::<S>::new("the composition's failure", move |_| bail!("{message}"));
        self.0.insert(
            0,
            Pass {
                failure: Some(failure),
                ..pass
            },
        );
        self
    }

    /// It was to put a pass `place` (before, after, …) one named `name` it lacks.
    fn missing(self, place: &str, name: &str) -> Self {
        let failure = say(
            messages::PASS_MISSING,
            &[("place", place), ("name", name), ("passes", &self.names().join(", "))],
        );
        self.failing(failure)
    }

    /// These passes, failing if they now have two passes with one name.
    fn unique(self) -> Self {
        match self.duplicate() {
            Some(failure) => self.failing(failure),
            None => self,
        }
    }

    /// What's wrong when two of the passes have one name: the first name a later pass repeats.
    fn duplicate(&self) -> Option<String> {
        let names = self.names();
        let repeated = names.iter().enumerate().find(|(at, name)| names[..*at].contains(name))?.1;
        Some(say(messages::PASS_DUPLICATE, &[("name", repeated), ("passes", &names.join(", "))]))
    }

    /// Fails, saying what's wrong, when the composition names a pass it doesn't have or has two passes with one name:
    /// an extraction checks it before it reads anything, so no other failure comes first.
    pub fn check(&self) -> Result<()> {
        if let Some(failure) = self.0.iter().find_map(|pass| pass.failure.as_deref()) {
            bail!("{failure}");
        }
        match self.duplicate() {
            Some(failure) => bail!("{failure}"),
            None => Ok(()),
        }
    }

    /// Checks the composition ([`Passes::check`]), then runs each pass over `state`, in order.
    pub fn run(&self, state: &mut S::At<'_>) -> Result<()> {
        self.check()?;
        self.0.iter().try_for_each(|pass| pass.run(state))
    }

    /// These passes with `add` inserted before the one named `name`. Without one, the composition fails when it runs,
    /// naming the passes it has.
    pub fn before(self, name: &str, add: impl IntoIterator<Item = Pass<S>>) -> Self {
        let mut this = self.unique();
        let Some(at) = this.index(name) else {
            return this.missing("before", name);
        };
        this.0.splice(at..at, add);
        this.unique()
    }

    /// These passes with `add` inserted after the one named `name`. Without one, the composition fails when it runs.
    pub fn after(self, name: &str, add: impl IntoIterator<Item = Pass<S>>) -> Self {
        let mut this = self.unique();
        let Some(at) = this.index(name) else {
            return this.missing("after", name);
        };
        this.0.splice(at + 1..at + 1, add);
        this.unique()
    }

    /// These passes with the one named `name` replaced by `with`. Without one, the composition fails when it runs.
    pub fn replace(self, name: &str, with: Pass<S>) -> Self {
        let mut this = self.unique();
        let Some(at) = this.index(name) else {
            return this.missing("in place of", name);
        };
        this.0[at] = with;
        this.unique()
    }

    /// These passes without the one named `name`. Without one, the composition fails when it runs. Two passes with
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
