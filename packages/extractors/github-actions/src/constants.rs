//! The names and texts `github-actions-jobs` writes its extraction with.

/// The extraction schema.
pub const SCHEMA: &str = "dag/v0";

/// The input naming the workflow file.
pub const WORKFLOW_PATH: &str = "workflowPath";

/// What the extraction's metadata says it read.
pub const SOURCE: &str = "GitHub Actions workflow declaration";

/// What the extraction doesn't evaluate.
pub const LIMITATION: &str = "Declaration graph only: a matrix expands and its values fill names and runners, but other expressions, reusable workflows' own jobs, conditions and runtime scheduling are not evaluated.";

/// The evidence kind each entity and relationship carries.
pub const EVIDENCE_KIND: &str = "github-actions-workflow";

/// The kinds of the trigger's and the jobs' entities, and of the relationships between them.
pub const TRIGGER: &str = "trigger";
pub const JOB: &str = "job";
pub const TRIGGERS: &str = "triggers";
pub const PRECEDES: &str = "precedes";

/// The trigger entity's ID's second part, after its kind: the workflow's `on`.
pub const TRIGGER_KEY: &str = "on";
