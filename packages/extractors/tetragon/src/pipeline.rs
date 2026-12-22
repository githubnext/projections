//! Stages: the steps that turn a revision's manifests into the extraction. [`defaults`] is the `tetragon-policies`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::{Database, Options, Sources, WorkloadKind, workload_kinds};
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

/// The sources stage ([`STAGE_SOURCES`]): the manifests `selection` selects ([`Options::sources`]).
pub fn sources_stage(selection: Sources) -> Stage {
    Stage::new(STAGE_SOURCES, move |database| database.find_sources(&selection))
}

/// The CRDs stage ([`STAGE_CRDS`]): the policy CRDs `paths` names ([`Options::crd_paths`]).
pub fn crds(paths: Option<Vec<String>>) -> Stage {
    Stage::new(STAGE_CRDS, move |database| database.read_crds(paths.as_deref()))
}

/// The policies stage ([`STAGE_POLICIES`]): every policy, a namespaced one without a namespace in `namespace`
/// ([`Options::namespace`]).
pub fn policies(namespace: Option<String>) -> Stage {
    Stage::new(STAGE_POLICIES, move |database| database.read_policies(namespace.as_deref()))
}

/// The agent stage ([`STAGE_AGENT`]): the Tetragon agent from the Helm values `path` names
/// ([`Options::agent_values_path`]).
pub fn agent_stage(path: Option<String>) -> Stage {
    Stage::new(STAGE_AGENT, move |database| database.add_agent(path.as_deref()))
}

/// The kernels stage ([`STAGE_KERNELS`]): the kernel profiles `path` describes ([`Options::kernel_profiles_path`]).
pub fn kernels_stage(path: Option<String>) -> Stage {
    Stage::new(STAGE_KERNELS, move |database| database.add_kernels(path.as_deref()))
}

/// The workloads stage ([`STAGE_WORKLOADS`]): the workloads of `kinds` ([`workload_kinds`], with a team's own) in the
/// files `patterns` selects ([`Options::workload_paths`]), a namespaced one without a namespace in `namespace`
/// ([`Options::namespace`]).
pub fn workloads_stage(patterns: Option<Vec<String>>, namespace: Option<String>, kinds: Vec<WorkloadKind>) -> Stage {
    Stage::new(STAGE_WORKLOADS, move |database| {
        database.add_workloads(patterns.as_deref(), namespace.as_deref(), &kinds)
    })
}

/// The `tetragon-policies` built-in: its stages, in order, each given its part of [`Options`], and the workloads stage
/// Kubernetes' workload kinds.
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        sources_stage(options.sources.clone()),
        crds(options.crd_paths.clone()),
        policies(options.namespace.clone()),
        agent_stage(options.agent_values_path.clone()),
        kernels_stage(options.kernel_profiles_path.clone()),
        workloads_stage(options.workload_paths.clone(), options.namespace.clone(), workload_kinds()),
    ])
}
