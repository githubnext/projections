//! Stages: the steps that turn a workflow file into the extraction. [`defaults`] is the `github-actions-jobs`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::Workflow;
use projections_extractor_sdk::pipeline;

/// Reads `inputs.workflowPath`, parses the workflow and reads what starts it.
pub const STAGE_WORKFLOW: &str = "github-actions-jobs/workflow";
/// Reads each job: its `needs`, checked against the jobs declared and for cycles, its label and its details.
pub const STAGE_JOBS: &str = "github-actions-jobs/jobs";
/// Draws the trigger and the jobs as entities, and the `triggers` and `precedes` relationships between them.
pub const STAGE_GRAPH: &str = "github-actions-jobs/graph";

/// The family of [`Workflow`]s, whatever context they borrow.
pub enum Workflows {}

impl pipeline::State for Workflows {
    type At<'c> = Workflow<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Workflows>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Workflows>;

/// The `github-actions-jobs` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_WORKFLOW, |workflow| workflow.read()),
        Stage::new(STAGE_JOBS, |workflow| workflow.read_jobs()),
        Stage::new(STAGE_GRAPH, |workflow| workflow.draw()),
    ])
}
