//! Stages: the steps that turn a revision's Terraform plan into the extraction. [`defaults`] is the
//! `terraform-infrastructure` built-in; an extension is the defaults with stages of its own put before or after a named one, or one
//! replaced.

use crate::Database;
use projections_extractor_sdk::pipeline;

/// Reads the plan or state document, or plans with trust.
pub const STAGE_PLAN: &str = "terraform-infrastructure/plan";
/// Draws each resource after apply, its module and the references between them.
pub const STAGE_GRAPH: &str = "terraform-infrastructure/graph";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The `terraform-infrastructure` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_PLAN, |database| database.read_plan()),
        Stage::new(STAGE_GRAPH, |database| database.draw()),
    ])
}
