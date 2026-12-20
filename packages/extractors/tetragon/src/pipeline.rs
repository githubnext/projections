//! Stages: the steps that turn a revision's manifests into the extraction. [`defaults`] is the `tetragon-policies`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::Database;
use projections_extractor_sdk::pipeline;

/// Finds the manifests to read: rendered ones, a chart or kustomization rendered with trust, or the YAML files that
/// mention `TracingPolicy`.
pub const STAGE_SOURCES: &str = "tetragon-policies/sources";
/// Reads the policy CRDs `inputs.crdPath` names, which policies are checked against.
pub const STAGE_CRDS: &str = "tetragon-policies/crds";
/// Reads every policy in the manifests into the model: its hooks, selectors, effects and the workloads it applies to.
pub const STAGE_POLICIES: &str = "tetragon-policies/policies";
/// Adds the Tetragon agent from its Helm values (`inputs.agentValuesPath`), and the policies its settings stop.
pub const STAGE_AGENT: &str = "tetragon-policies/agent";
/// Adds the kernel profiles of the nodes (`inputs.kernelProfilesPath`), and what in the policies they can't load.
pub const STAGE_KERNELS: &str = "tetragon-policies/kernels";
/// Adds the repository's workloads (`inputs.workloadPaths`), and which policies cover them.
pub const STAGE_WORKLOADS: &str = "tetragon-policies/workloads";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The `tetragon-policies` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_SOURCES, |database| database.find_sources()),
        Stage::new(STAGE_CRDS, |database| database.read_crds()),
        Stage::new(STAGE_POLICIES, |database| database.read_policies()),
        Stage::new(STAGE_AGENT, |database| database.add_agent()),
        Stage::new(STAGE_KERNELS, |database| database.add_kernels()),
        Stage::new(STAGE_WORKLOADS, |database| database.add_workloads()),
    ])
}
