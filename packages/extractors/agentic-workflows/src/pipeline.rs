//! Stages: the steps that turn a revision's agentic workflows into the extraction. [`defaults`] is the
//! `github-agentic-workflows` built-in; an extension is the defaults with stages of its own put before or after a named
//! one, or one replaced.

use crate::Workflows;
use projections_extractor_sdk::pipeline;

/// Reads `inputs.classes` ([`Workflows::classes`]) and finds the workflow files `inputs.paths` and `inputs.exclude`
/// select ([`Workflows::files`]).
pub const STAGE_FILES: &str = "github-agentic-workflows/files";
/// Reads each workflow file: its front matter, gh-aw's renames applied, and every file it imports
/// ([`Workflows::workflows`]).
pub const STAGE_WORKFLOWS: &str = "github-agentic-workflows/workflows";
/// Checks each workflow's compiled lock file ([`crate::Workflow::lock`]).
pub const STAGE_LOCKS: &str = "github-agentic-workflows/locks";
/// Derives what each workflow may do and how it runs: capabilities, permissions, triggers, safe outputs, engine,
/// budgets, secrets, skills, and the fields gh-aw doesn't know or has renamed.
pub const STAGE_CAPABILITIES: &str = "github-agentic-workflows/capabilities";
/// Puts workflows in the groups `inputs.groups` declares ([`crate::Workflow::group`]).
pub const STAGE_GROUPS: &str = "github-agentic-workflows/groups";
/// Draws each workflow and group, the workflows each one dispatches, and what each group contains.
pub const STAGE_GRAPH: &str = "github-agentic-workflows/graph";

/// The family of [`Workflows`] states, whatever context they borrow.
pub enum WorkflowsFamily {}

impl pipeline::State for WorkflowsFamily {
    type At<'c> = Workflows<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<WorkflowsFamily>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<WorkflowsFamily>;

/// The `github-agentic-workflows` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_FILES, |workflows| workflows.find_files()),
        Stage::new(STAGE_WORKFLOWS, |workflows| workflows.read_workflows()),
        Stage::new(STAGE_LOCKS, |workflows| workflows.check_locks()),
        Stage::new(STAGE_CAPABILITIES, |workflows| workflows.derive_capabilities()),
        Stage::new(STAGE_GROUPS, |workflows| workflows.group()),
        Stage::new(STAGE_GRAPH, |workflows| workflows.draw()),
    ])
}
