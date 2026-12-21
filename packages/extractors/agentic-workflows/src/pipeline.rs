//! Stages: the steps that turn a revision's agentic workflows into the extraction. [`defaults`] is the
//! `github-agentic-workflows` built-in; an extension is the defaults with stages of its own put before or after a named
//! one, or one replaced.

use crate::{Classes, Groups, Options, Workflows};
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

/// The files stage ([`STAGE_FILES`]): the workflow files `paths` (default [`crate::DEFAULT_PATHS`]) select without
/// those `exclude` matches ([`Options`]).
pub fn files(paths: Option<Vec<String>>, exclude: Vec<String>) -> Stage {
    Stage::new(STAGE_FILES, move |workflows| workflows.find_files(paths.as_deref(), &exclude))
}

/// The workflows stage ([`STAGE_WORKFLOWS`]): each workflow file read, with the classes `classes` declares
/// ([`Options::classes`]).
pub fn workflows(classes: Classes) -> Stage {
    Stage::new(STAGE_WORKFLOWS, move |workflows| workflows.read_workflows(&classes))
}

/// The locks stage ([`STAGE_LOCKS`]): each workflow's compiled lock file checked.
pub fn locks() -> Stage {
    Stage::new(STAGE_LOCKS, |workflows| workflows.check_locks())
}

/// The capabilities stage ([`STAGE_CAPABILITIES`]): what each workflow may do and how it runs, with the classes
/// `classes` declares ([`Options::classes`]).
pub fn capabilities_stage(classes: Classes) -> Stage {
    Stage::new(STAGE_CAPABILITIES, move |workflows| workflows.derive_capabilities(&classes))
}

/// The groups stage ([`STAGE_GROUPS`]): each workflow in the group `groups` gives it ([`Options::groups`]).
pub fn groups_stage(groups: Groups) -> Stage {
    Stage::new(STAGE_GROUPS, move |workflows| workflows.group(&groups))
}

/// The graph stage ([`STAGE_GRAPH`]): the workflows, their groups and the workflows each one dispatches.
pub fn graph() -> Stage {
    Stage::new(STAGE_GRAPH, |workflows| workflows.draw())
}

/// The `github-agentic-workflows` built-in: its stages, in order, each given its part of [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        files(options.paths.clone(), options.exclude.clone()),
        workflows(options.classes.clone()),
        locks(),
        capabilities_stage(options.classes.clone()),
        groups_stage(options.groups.clone()),
        graph(),
    ])
}
