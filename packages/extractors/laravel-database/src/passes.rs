//! Passes: the steps that turn a revision's migrations into the extraction. [`defaults`] is the `laravel-schema`
//! built-in; an extension is the defaults with passes of its own put before or after a named one, or one replaced.

use crate::Schema;
use anyhow::{Result, bail};

/// Reads each application's schema dump and migrations ([`Schema::applications`]).
pub const PASS_FILES: &str = "files";
/// Applies each application's dump and migrations with the team's macros ([`Schema::macros`]).
pub const PASS_APPLY: &str = "apply";
/// Draws each application's tables, columns, indexes and foreign keys as entities and relationships.
pub const PASS_TABLES: &str = "tables";

/// How a pass runs.
type Run = dyn Fn(&mut Schema) -> Result<()>;

/// One named step of a composition.
pub struct Pass {
    pub name: String,
    run: Box<Run>,
    /// What's wrong with the composition, for the pass that reports it, which no name finds.
    failure: Option<String>,
}

impl Pass {
    /// A pass named `name` that runs `run`.
    pub fn new(name: &str, run: impl Fn(&mut Schema) -> Result<()> + 'static) -> Self {
        Pass {
            name: name.to_owned(),
            run: Box::new(run),
            failure: None,
        }
    }

    /// Runs it over `schema`. Its failure is the extraction's, as it is.
    pub(crate) fn run(&self, schema: &mut Schema) -> Result<()> {
        (self.run)(schema)
    }
}

/// An ordered composition.
#[derive(Default)]
pub struct Passes(pub Vec<Pass>);

impl Passes {
    fn index(&self, name: &str) -> Option<usize> {
        self.0.iter().position(|pass| pass.failure.is_none() && pass.name == name)
    }

    /// A pass that fails the composition before any other runs: it was to put a pass `place` (before, after, …) one
    /// named `name` it lacks, so no other pass's failure comes first.
    /// The first such failure stands: a later one doesn't replace it.
    fn missing(mut self, place: &str, name: &str) -> Self {
        if self.0.iter().any(|pass| pass.failure.is_some()) {
            return self;
        }
        let names: Vec<&str> = self.0.iter().map(|pass| pass.name.as_str()).collect();
        let failure = format!(
            "the composition was to run a pass {place} `{name}`, which it doesn't have; its passes are {}",
            names.join(", ")
        );
        let message = failure.clone();
        let pass = Pass::new(&format!("missing {name}"), move |_| bail!("{message}"));
        self.0.insert(
            0,
            Pass {
                failure: Some(failure),
                ..pass
            },
        );
        self
    }

    /// Fails, saying what's wrong, when the composition names a pass it doesn't have: an extraction checks it before it
    /// reads anything, so no other failure comes first.
    pub fn check(&self) -> Result<()> {
        match self.0.iter().find_map(|pass| pass.failure.as_deref()) {
            Some(failure) => bail!("{failure}"),
            None => Ok(()),
        }
    }

    /// These passes with `add` inserted before the one named `name`. Without one, the composition fails when it runs,
    /// naming the passes it has.
    pub fn before(mut self, name: &str, add: impl IntoIterator<Item = Pass>) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("before", name);
        };
        self.0.splice(at..at, add);
        self
    }

    /// These passes with `add` inserted after the one named `name`. Without one, the composition fails when it runs.
    pub fn after(mut self, name: &str, add: impl IntoIterator<Item = Pass>) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("after", name);
        };
        self.0.splice(at + 1..at + 1, add);
        self
    }

    /// These passes with the one named `name` replaced by `with`. Without one, the composition fails when it runs.
    pub fn replace(mut self, name: &str, with: Pass) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("in place of", name);
        };
        self.0[at] = with;
        self
    }

    /// These passes without the one named `name`. Without one, the composition fails when it runs.
    pub fn without(mut self, name: &str) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("without", name);
        };
        self.0.remove(at);
        self
    }
}

/// The `laravel-schema` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes(vec![
        Pass::new(PASS_FILES, |schema| schema.read_files()),
        Pass::new(PASS_APPLY, |schema| schema.apply()),
        Pass::new(PASS_TABLES, |schema| schema.draw()),
    ])
}
