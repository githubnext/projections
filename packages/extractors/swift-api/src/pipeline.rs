//! Stages: the steps that turn a package's symbol graphs into the extraction. [`defaults`] is the `swift-public-api`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one
//! replaced.

use crate::{Database, Graphs, Options};
use projections_extractor_sdk::pipeline;

/// Reads or dumps the symbol graphs, and chooses the modules whose declarations are the API.
pub const STAGE_GRAPHS: &str = "swift-public-api/graphs";
/// Leaves out what the package's modules re-export from outside the package, a `re-export` declaration each.
pub const STAGE_REEXPORTS: &str = "swift-public-api/re-exports";
/// Converts the modules' public symbols into declarations with their contract facts.
pub const STAGE_DECLARATIONS: &str = "swift-public-api/declarations";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The graphs stage ([`STAGE_GRAPHS`]): the symbol graphs `graphs` imports, or dumps for the package in `package`, and
/// the modules `modules` names, else those the graphs or the package show ([`Options`]).
pub fn graphs_stage(package: String, graphs: Graphs, modules: Option<Vec<String>>) -> Stage {
    Stage::new(STAGE_GRAPHS, move |database| {
        database.read_graphs(&package, &graphs, modules.as_deref())
    })
}

/// The re-exports stage ([`STAGE_REEXPORTS`]): leaves out of the graphs the declarations of the modules the package
/// re-exports from outside it, each such module a `re-export` declaration of the module that re-exports it.
pub fn reexports() -> Stage {
    Stage::new(STAGE_REEXPORTS, |database| database.separate_reexports())
}

/// The declarations stage ([`STAGE_DECLARATIONS`]): each module's public symbols as declarations.
pub fn declarations() -> Stage {
    Stage::new(STAGE_DECLARATIONS, |database| database.declare())
}

/// The `swift-public-api` built-in: its stages, in order, the graphs stage given [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        graphs_stage(options.package.clone(), options.graphs.clone(), options.modules.clone()),
        reexports(),
        declarations(),
    ])
}
