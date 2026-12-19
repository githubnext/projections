//! Passes: the steps that turn a revision's SCIP index into the extraction. [`defaults`] is the `scip-file-references`
//! built-in; an extension is the defaults with passes of its own put before or after a named one, or one replaced.

use crate::Database;
use projections_extractor_sdk::passes;

/// Reads the index `inputs.index` names, or runs `inputs.indexer` (with trust).
pub const PASS_INDEX: &str = "index";
/// Keeps each document of a file the revision has, by its repository-relative path.
pub const PASS_DOCUMENTS: &str = "documents";
/// Finds the files that define each symbol.
pub const PASS_DEFINITIONS: &str = "definitions";
/// Connects each file to the files whose definitions it refers to.
pub const PASS_REFERENCES: &str = "references";
/// Draws the connected files and their references.
pub const PASS_GRAPH: &str = "graph";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl passes::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<Databases>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<Databases>;

/// The `scip-file-references` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_INDEX, |database| database.read_index()),
        Pass::new(PASS_DOCUMENTS, |database| database.read_documents()),
        Pass::new(PASS_DEFINITIONS, |database| database.find_definitions()),
        Pass::new(PASS_REFERENCES, |database| database.find_references()),
        Pass::new(PASS_GRAPH, |database| database.draw()),
    ])
}
