//! Stages: the steps that turn a package's symbol graphs into the extraction. [`defaults`] is the `swift-public-api`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one
//! replaced.

use crate::Database;
use projections_extractor_sdk::pipeline;

/// Reads or dumps the symbol graphs, and chooses the modules whose declarations are the API.
pub const STAGE_GRAPHS: &str = "swift-public-api/graphs";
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

/// The `swift-public-api` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_GRAPHS, |database| database.read_graphs()),
        Stage::new(STAGE_DECLARATIONS, |database| database.declare()),
    ])
}
