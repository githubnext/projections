//! Stages: the steps that turn a revision's Terraform modules into the extraction. [`defaults`] is the
//! `terraform-modules` built-in; an extension is the defaults with stages of its own put before or after a named one, or one
//! replaced.

use crate::Database;
use projections_extractor_sdk::pipeline;

/// Selects the `.tf` files to read.
pub const STAGE_FILES: &str = "terraform-modules/files";
/// Reads the files into modules and their declarations, with the values of names that hold a secret replaced.
pub const STAGE_CONFIGURATION: &str = "terraform-modules/configuration";
/// Draws each module and declaration, and the references between them.
pub const STAGE_GRAPH: &str = "terraform-modules/graph";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The `terraform-modules` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_FILES, |database| database.select_files()),
        Stage::new(STAGE_CONFIGURATION, |database| database.read_configuration()),
        Stage::new(STAGE_GRAPH, |database| database.draw()),
    ])
}
