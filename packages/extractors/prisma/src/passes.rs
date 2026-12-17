//! Passes: the steps that turn a revision's Prisma schema into the extraction. [`defaults`] is the `prisma-schema`
//! built-in; an extension is the defaults with passes of its own put before or after a named one, or one
//! replaced.

use crate::Database;
use anyhow::{Result, bail};

/// Finds the schema files and reads them.
pub const PASS_FILES: &str = "files";
/// Parses each schema file into its blocks, with their documentation comments.
pub const PASS_PARSE: &str = "parse";
/// Resolves the files' blocks into one validated data model.
pub const PASS_RESOLVE: &str = "resolve";
/// Draws each table and view, its columns, keys and indexes, the relations between them and the enums, as entities.
pub const PASS_ENTITIES: &str = "entities";
/// Draws the definition's conventions (`inputs.conventions`) on the entities: nothing without them.
pub const PASS_CONVENTIONS: &str = "conventions";

/// How a pass runs.
type Run = dyn Fn(&mut Database) -> Result<()>;

/// One named step of a composition.
pub struct Pass {
    pub name: String,
    run: Box<Run>,
    /// What's wrong with the composition, for the pass that reports it, which no name finds.
    failure: Option<String>,
}

impl Pass {
    /// A pass named `name` that runs `run`.
    pub fn new(name: &str, run: impl Fn(&mut Database) -> Result<()> + 'static) -> Self {
        Pass {
            name: name.to_owned(),
            run: Box::new(run),
            failure: None,
        }
    }

    /// Runs it over `database`. Its failure is the extraction's, as it is: an option that isn't valid says so.
    pub(crate) fn run(&self, database: &mut Database) -> Result<()> {
        (self.run)(database)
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

/// The `prisma-schema` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes(vec![
        Pass::new(PASS_FILES, |database| database.read_files()),
        Pass::new(PASS_PARSE, |database| database.parse()),
        Pass::new(PASS_RESOLVE, |database| database.resolve()),
        Pass::new(PASS_ENTITIES, |database| database.draw()),
        Pass::new(PASS_CONVENTIONS, crate::conventions::run),
    ])
}
