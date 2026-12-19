//! Passes: the steps that turn a revision's Terraform modules into the extraction. [`defaults`] is the
//! `terraform-modules` built-in; an extension is the defaults with passes of its own put before or after a named one, or one
//! replaced.

use crate::Database;
use projections_extractor_sdk::passes;

/// Selects the `.tf` files to read.
pub const PASS_FILES: &str = "files";
/// Reads the files into modules and their declarations, with the values of names that hold a secret replaced.
pub const PASS_CONFIGURATION: &str = "configuration";
/// Draws each module and declaration, and the references between them.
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

/// The `terraform-modules` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_FILES, |database| database.select_files()),
        Pass::new(PASS_CONFIGURATION, |database| database.read_configuration()),
        Pass::new(PASS_GRAPH, |database| database.draw()),
    ])
}
