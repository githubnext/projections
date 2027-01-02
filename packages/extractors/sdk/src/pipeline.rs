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
//! A stage says what it requires of earlier stages and what it promises later ones as [`Guarantee`]s (decision 0231):
//! it `needs` one an earlier stage `gives`, rather than relying on the order or names of the stages. A composition in
//! which a stage needs a guarantee no earlier stage gives, or a replacement drops one the stage it replaces gave, fails
//! when it is checked or run, before any stage runs; a guarantee with a check fails the stage that gives it when, once
//! that stage has run, the check finds it doesn't hold. A stage that declares none is checked for none.
//!
//! ```
//! use projections_extractor_sdk::pipeline::{self, Guarantee, Plain};
//!
//! type Stage = pipeline::Stage<Plain<Vec<String>>>;
//!
//! // What a later stage may rely on once `strip` has run: the internal declarations are gone.
//! let stripped = Guarantee::new("typescript-public-api", "internal-stripped")
//!     .checked(|names: &Vec<String>| !names.iter().any(|name| name.starts_with('_')));
//! let strip = Stage::new("typescript-public-api/strip", |names| {
//!     names.retain(|name| !name.starts_with('_'));
//!     Ok(())
//! })
//! .gives(&stripped);
//! let report = Stage::new("acme/report", |_| Ok(())).needs(&stripped);
//! let pipeline = pipeline::Pipeline::from(vec![strip, report]);
//! let mut names = vec!["api".to_owned(), "_internal".to_owned()];
//! pipeline.run(&mut names).unwrap();
//! assert_eq!(names, ["api"]);
//! ```

use crate::contract::messages;
use crate::say::say;
use anyhow::{Result, bail};
use std::marker::PhantomData;
use std::rc::Rc;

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

/// What separates a guarantee's extractor from its name in its value, so the value never equals a stage's name.
const GUARANTEE_MARKER: &str = "/guarantee/";

/// Whether a guarantee's promise holds of the state.
type Check<S> = dyn for<'c> Fn(&<S as State>::At<'c>) -> bool;

/// What a stage promises the stages after it, which they may need: a value, `<extractor>/guarantee/<name>`, and
/// optionally a check of the state that says whether the promise holds. A library exports its guarantees beside its
/// stages' names, each documented with what holds once it's given, and names each for that state
/// (`internal-stripped`, not `strip`). Its value never equals a stage's name.
pub struct Guarantee<S: State> {
    value: String,
    /// Its checks, each of which must hold: none, one, or those of the stage a replacement keeps them from.
    checks: Vec<Rc<Check<S>>>,
}

impl<S: State> Clone for Guarantee<S> {
    fn clone(&self) -> Self {
        Guarantee {
            value: self.value.clone(),
            checks: self.checks.clone(),
        }
    }
}

impl<S: State> Guarantee<S> {
    /// The guarantee `name` of the extractor `extractor`, each lowercase words joined by hyphens and starting with a
    /// letter (`typescript-public-api`, `internal-stripped`), as a stage's namespace and name are, without a check. Fails, with the SDK contract's words, when one
    /// isn't.
    pub fn try_new(extractor: &str, name: &str) -> Result<Self> {
        // As a stage's namespace and name are: lowercase words joined by hyphens, the first starting with a letter.
        let words = |text: &str| {
            text.starts_with(|c: char| c.is_ascii_lowercase())
                && text
                    .split('-')
                    .all(|word| !word.is_empty() && word.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
        };
        if !words(extractor) || !words(name) {
            bail!("{}", say(messages::GUARANTEE_NAME, &[("extractor", extractor), ("name", name)]));
        }
        Ok(Guarantee {
            value: format!("{extractor}{GUARANTEE_MARKER}{name}"),
            checks: Vec::new(),
        })
    }

    /// [`Guarantee::try_new`], for a guarantee a library names once: a name that isn't valid is a bug in it, so it
    /// panics, saying why.
    pub fn new(extractor: &str, name: &str) -> Self {
        Self::try_new(extractor, name).unwrap_or_else(|error| panic!("{error}"))
    }

    /// The guarantee whose value is `value` (`<extractor>/guarantee/<name>`), without a check: so a library can name
    /// its guarantees' values as constants, beside its stages' names. Fails when `value` isn't one.
    pub fn try_from_value(value: &str) -> Result<Self> {
        match value.split_once(GUARANTEE_MARKER) {
            Some((extractor, name)) => Self::try_new(extractor, name),
            None => bail!("`{value}` isn't a guarantee's value, which is <extractor>{GUARANTEE_MARKER}<name>"),
        }
    }

    /// [`Guarantee::try_from_value`], for a value a library names once: one that isn't valid is a bug in it, so it
    /// panics, saying why.
    pub fn from_value(value: &str) -> Self {
        Self::try_from_value(value).unwrap_or_else(|error| panic!("{error}"))
    }

    /// This guarantee, checked: once a stage that gives it has run, `check` says whether its promise holds of the
    /// state, and the stage fails when it doesn't. Give one where it's cheap and meaningful. Checked again, each check
    /// must hold.
    pub fn checked(mut self, check: impl for<'c> Fn(&S::At<'c>) -> bool + 'static) -> Self {
        self.checks.push(Rc::new(check));
        self
    }

    /// Its value: `<extractor>/guarantee/<name>`.
    pub fn value(&self) -> &str {
        &self.value
    }
}

/// One named step of a pipeline.
pub struct Stage<S: State> {
    pub name: String,
    run: Box<Run<S>>,
    /// What's wrong with the composition, for the stage that reports it, which no name finds.
    failure: Option<String>,
    /// The guarantees it gives the stages after it.
    gives: Vec<Guarantee<S>>,
    /// The values of the guarantees it needs an earlier stage to give.
    needs: Vec<String>,
}

impl<S: State> Stage<S> {
    /// A stage named `name` that runs `run`. Name it through the library's alias (`Stage::new`), which fixes the state,
    /// so a closure's parameter needs no type.
    pub fn new(name: &str, run: impl for<'c> Fn(&mut S::At<'c>) -> Result<()> + 'static) -> Self {
        Stage {
            name: name.to_owned(),
            run: Box::new(run),
            failure: None,
            gives: Vec::new(),
            needs: Vec::new(),
        }
    }

    /// This stage, giving `guarantee` to the stages after it.
    pub fn gives(mut self, guarantee: &Guarantee<S>) -> Self {
        self.gives.push(guarantee.clone());
        self
    }

    /// This stage, needing a stage before it to give `guarantee`.
    pub fn needs(mut self, guarantee: &Guarantee<S>) -> Self {
        self.needs.push(guarantee.value.clone());
        self
    }

    /// The values of the guarantees it gives, in the order it declares them.
    pub fn given(&self) -> impl Iterator<Item = &str> {
        self.gives.iter().map(Guarantee::value)
    }

    /// The values of the guarantees it needs, in the order it declares them.
    pub fn needed(&self) -> impl Iterator<Item = &str> {
        self.needs.iter().map(String::as_str)
    }

    /// Whether it gives the guarantee whose value is `value`.
    fn gives_value(&self, value: &str) -> bool {
        self.gives.iter().any(|given| given.value == value)
    }

    /// Runs it over `state`, then checks each guarantee it gives that has a check. Its failure is the extraction's, as
    /// it is: an option that isn't valid says so.
    pub fn run(&self, state: &mut S::At<'_>) -> Result<()> {
        (self.run)(state)?;
        for given in &self.gives {
            if given.checks.iter().any(|check| !check(state)) {
                bail!(
                    "{}",
                    say(messages::GUARANTEE_BROKEN, &[("stage", &self.name), ("guarantee", &given.value)])
                );
            }
        }
        Ok(())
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

    /// What's wrong when a stage needs a guarantee no stage before it gives: the first such need, in the order the
    /// stages run, naming the first stage after it that gives it, if one does.
    fn unmet(&self) -> Option<String> {
        let stages: Vec<&Stage<S>> = self.stages().collect();
        stages.iter().enumerate().find_map(|(at, stage)| {
            let need = stage
                .needs
                .iter()
                .find(|need| !stages[..at].iter().any(|earlier| earlier.gives_value(need)))?;
            let pair = [("stage", stage.name.as_str()), ("guarantee", need.as_str())];
            Some(match stages[at + 1..].iter().find(|later| later.gives_value(need)) {
                Some(giver) => say(messages::GUARANTEE_GIVEN_LATER, &[pair[0], pair[1], ("giver", &giver.name)]),
                None => say(messages::GUARANTEE_NOT_GIVEN, &pair),
            })
        })
    }

    /// Fails, saying what's wrong, when the composition names a stage it doesn't have, has two stages with one name,
    /// drops a guarantee in a replacement or runs a stage before any stage gives a guarantee it needs: an extraction
    /// checks it before it reads anything, so no other failure comes first.
    pub fn check(&self) -> Result<()> {
        if let Some(failure) = self.0.iter().find_map(|stage| stage.failure.as_deref()) {
            bail!("{failure}");
        }
        match self.duplicate().or_else(|| self.unmet()) {
            Some(failure) => bail!("{failure}"),
            None => Ok(()),
        }
    }

    /// Checks the composition ([`Pipeline::check`]), then runs each stage over `state`, in order.
    pub fn run(&self, state: &mut S::At<'_>) -> Result<()> {
        self.check()?;
        self.0.iter().try_for_each(|stage| stage.run(state))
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

    /// These stages with the one named `name` replaced by `with`. Without one, when `with` has another stage's name, or
    /// else when it doesn't give each guarantee the stage it replaces gave, the composition fails when it runs. A guarantee `with` gives without a
    /// check keeps the replaced stage's checks of it, each of which must hold.
    pub fn replace(self, name: &str, with: Stage<S>) -> Self {
        let mut this = self.unique();
        let Some(at) = this.index(name) else {
            return this.missing("in place of", name);
        };
        let replaced = std::mem::replace(&mut this.0[at], with);
        // A name the replacement repeats is the composition's failure before any guarantee it drops.
        if let Some(failure) = this.duplicate() {
            return this.failing(failure);
        }
        // A guarantee the replacement gives without a check keeps the check of the stage it replaces, so a wrapper
        // that skips the stage it wraps is still found out.
        for given in this.0[at].gives.iter_mut().filter(|given| given.checks.is_empty()) {
            let kept = replaced.gives.iter().filter(|old| old.value == given.value);
            given.checks = kept.flat_map(|old| old.checks.iter().cloned()).collect();
        }
        let dropped = replaced.gives.iter().find(|given| !this.0[at].gives_value(&given.value));
        if let Some(dropped) = dropped {
            let failure = say(
                messages::GUARANTEE_DROPPED,
                &[
                    ("stage", &this.0[at].name),
                    ("replaced", &replaced.name),
                    ("guarantee", &dropped.value),
                ],
            );
            return this.failing(failure);
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    type Names = Plain<Vec<String>>;

    #[test]
    fn a_guarantee_s_value_names_it_again_and_another_string_does_not() {
        let stripped = Guarantee::<Names>::new("typescript-public-api", "internal-stripped");
        assert_eq!(Guarantee::<Names>::from_value(stripped.value()).value(), stripped.value());
        // A stage's name is never a guarantee's value.
        assert!(Guarantee::<Names>::try_from_value("typescript-public-api/strip").is_err());
        assert!(Guarantee::<Names>::try_from_value("typescript-public-api/guarantee/Internal").is_err());
    }

    #[test]
    fn a_replacement_keeps_every_check_the_stage_it_replaces_declares() {
        let stripped = Guarantee::<Names>::new("typescript-public-api", "internal-stripped");
        let strip = Stage::new("strip", |_| Ok(()))
            .gives(&stripped.clone().checked(|_| true))
            .gives(&stripped.clone().checked(|_| false));
        let pipeline = Pipeline::from(vec![strip]).replace("strip", Stage::new("wrapped", |_| Ok(())).gives(&stripped));
        assert!(pipeline.run(&mut Vec::new()).is_err());
    }

    #[test]
    fn a_replacement_keeps_a_check_the_stage_it_replaces_declares_after_an_unchecked_one() {
        let stripped = Guarantee::<Names>::new("typescript-public-api", "internal-stripped");
        let strip = Stage::new("strip", |_| Ok(()))
            .gives(&stripped)
            .gives(&stripped.clone().checked(|_| false));
        let pipeline = Pipeline::from(vec![strip]).replace("strip", Stage::new("wrapped", |_| Ok(())).gives(&stripped));
        let error = pipeline.run(&mut Vec::new()).unwrap_err();
        assert_eq!(
            error.to_string(),
            "`wrapped` gives `typescript-public-api/guarantee/internal-stripped`, which doesn't hold once it has run"
        );
    }
}
