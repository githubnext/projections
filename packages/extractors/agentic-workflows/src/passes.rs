//! Passes: the steps that turn a revision's agentic workflows into the extraction. [`defaults`] is the
//! `github-agentic-workflows` built-in; an extension is the defaults with passes of its own put before or after a named
//! one, or one replaced.

use crate::Workflows;
use projections_extractor_sdk::passes;

/// Reads `inputs.classes` ([`Workflows::classes`]) and finds the workflow files `inputs.paths` and `inputs.exclude`
/// select ([`Workflows::files`]).
pub const PASS_FILES: &str = "files";
/// Reads each workflow file: its front matter, gh-aw's renames applied, and every file it imports
/// ([`Workflows::workflows`]).
pub const PASS_WORKFLOWS: &str = "workflows";
/// Checks each workflow's compiled lock file ([`crate::Workflow::lock`]).
pub const PASS_LOCKS: &str = "locks";
/// Derives what each workflow may do and how it runs: capabilities, permissions, triggers, safe outputs, engine,
/// budgets, secrets, skills, and the fields gh-aw doesn't know or has renamed.
pub const PASS_CAPABILITIES: &str = "capabilities";
/// Puts workflows in the groups `inputs.groups` declares ([`crate::Workflow::group`]).
pub const PASS_GROUPS: &str = "groups";
/// Draws each workflow and group, the workflows each one dispatches, and what each group contains.
pub const PASS_GRAPH: &str = "graph";

/// The family of [`Workflows`] states, whatever context they borrow.
pub enum WorkflowsFamily {}

impl passes::State for WorkflowsFamily {
    type At<'c> = Workflows<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<WorkflowsFamily>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<WorkflowsFamily>;

/// The `github-agentic-workflows` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_FILES, |workflows| workflows.find_files()),
        Pass::new(PASS_WORKFLOWS, |workflows| workflows.read_workflows()),
        Pass::new(PASS_LOCKS, |workflows| workflows.check_locks()),
        Pass::new(PASS_CAPABILITIES, |workflows| workflows.derive_capabilities()),
        Pass::new(PASS_GROUPS, |workflows| workflows.group()),
        Pass::new(PASS_GRAPH, |workflows| workflows.draw()),
    ])
}
