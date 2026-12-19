//! Passes: the steps that turn a revision's Terraform plan into the extraction. [`defaults`] is the
//! `terraform-infrastructure` built-in; an extension is the defaults with passes of its own put before or after a named one, or one
//! replaced.

use crate::Database;
use projections_extractor_sdk::passes;

/// Reads the plan or state document, or plans with trust.
pub const PASS_PLAN: &str = "plan";
/// Draws each resource after apply, its module and the references between them.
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

/// The `terraform-infrastructure` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_PLAN, |database| database.read_plan()),
        Pass::new(PASS_GRAPH, |database| database.draw()),
    ])
}
