//! Passes: the steps that turn a workflow file into the extraction. [`defaults`] is the `github-actions-jobs`
//! built-in; an extension is the defaults with passes of its own put before or after a named one, or one replaced.

use crate::Workflow;
use projections_extractor_sdk::passes;

/// Reads `inputs.workflowPath`, parses the workflow and reads what starts it.
pub const PASS_WORKFLOW: &str = "workflow";
/// Reads each job: its `needs`, checked against the jobs declared and for cycles, its label and its details.
pub const PASS_JOBS: &str = "jobs";
/// Draws the trigger and the jobs as entities, and the `triggers` and `precedes` relationships between them.
pub const PASS_GRAPH: &str = "graph";

/// The family of [`Workflow`]s, whatever context they borrow.
pub enum Workflows {}

impl passes::State for Workflows {
    type At<'c> = Workflow<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<Workflows>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<Workflows>;

/// The `github-actions-jobs` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_WORKFLOW, |workflow| workflow.read()),
        Pass::new(PASS_JOBS, |workflow| workflow.read_jobs()),
        Pass::new(PASS_GRAPH, |workflow| workflow.draw()),
    ])
}
