//! Stages: the steps that turn a revision's Terraform plan into the extraction. [`defaults`] is the
//! `terraform-infrastructure` built-in; an extension is the defaults with stages of its own put before or after a named one, or one
//! replaced.

use crate::{Database, Options, Plan};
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

/// The plan stage ([`STAGE_PLAN`]): the plan or state document `plan` names, or Terraform shows ([`Options`]).
pub fn plan_stage(plan: Plan) -> Stage {
    Stage::new(STAGE_PLAN, move |database| database.read_plan(&plan))
}

/// The graph stage ([`STAGE_GRAPH`]): the document's resources, modules and references.
pub fn graph_stage() -> Stage {
    Stage::new(STAGE_GRAPH, |database| {
        let drawn = database.entities.len();
        database.draw()?;
        // What the plan says is drawn as it says it, never as a number.
        if let Some(entities) = database.entities.get_mut(drawn..) {
            projections_extractor_sdk::numbers::mark_data(entities);
        }
        Ok(())
    })
}

/// The `terraform-infrastructure` built-in: its stages, in order, the plan stage given [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![plan_stage(options.plan.clone()), graph_stage()])
}
