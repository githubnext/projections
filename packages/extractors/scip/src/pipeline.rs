//! Stages: the steps that turn a revision's SCIP index into the extraction. [`defaults`] is the `scip-file-references`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::Database;
use projections_extractor_sdk::pipeline;

/// Reads the index `inputs.index` names, or runs `inputs.indexer` (with trust).
pub const STAGE_INDEX: &str = "scip-file-references/index";
/// Keeps each document of a file the revision has, by its repository-relative path.
pub const STAGE_DOCUMENTS: &str = "scip-file-references/documents";
/// Finds the files that define each symbol.
pub const STAGE_DEFINITIONS: &str = "scip-file-references/definitions";
/// Connects each file to the files whose definitions it refers to.
pub const STAGE_REFERENCES: &str = "scip-file-references/references";
/// Draws the connected files and their references.
pub const STAGE_GRAPH: &str = "scip-file-references/graph";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The `scip-file-references` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_INDEX, |database| database.read_index()),
        Stage::new(STAGE_DOCUMENTS, |database| database.read_documents()),
        Stage::new(STAGE_DEFINITIONS, |database| database.find_definitions()),
        Stage::new(STAGE_REFERENCES, |database| database.find_references()),
        Stage::new(STAGE_GRAPH, |database| database.draw()),
    ])
}
