//! Passes: the steps that turn a revision's manifests into the extraction. [`defaults`] is the `tetragon-policies`
//! built-in; an extension is the defaults with passes of its own put before or after a named one, or one replaced.

use crate::Database;
use projections_extractor_sdk::passes;

/// Finds the manifests to read: rendered ones, a chart or kustomization rendered with trust, or the YAML files that
/// mention `TracingPolicy`.
pub const PASS_SOURCES: &str = "sources";
/// Reads the policy CRDs `inputs.crdPath` names, which policies are checked against.
pub const PASS_CRDS: &str = "crds";
/// Reads every policy in the manifests into the model: its hooks, selectors, effects and the workloads it applies to.
pub const PASS_POLICIES: &str = "policies";
/// Adds the Tetragon agent from its Helm values (`inputs.agentValuesPath`), and the policies its settings stop.
pub const PASS_AGENT: &str = "agent";
/// Adds the kernel profiles of the nodes (`inputs.kernelProfilesPath`), and what in the policies they can't load.
pub const PASS_KERNELS: &str = "kernels";
/// Adds the repository's workloads (`inputs.workloadPaths`), and which policies cover them.
pub const PASS_WORKLOADS: &str = "workloads";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl passes::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<Databases>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<Databases>;

/// The `tetragon-policies` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_SOURCES, |database| database.find_sources()),
        Pass::new(PASS_CRDS, |database| database.read_crds()),
        Pass::new(PASS_POLICIES, |database| database.read_policies()),
        Pass::new(PASS_AGENT, |database| database.add_agent()),
        Pass::new(PASS_KERNELS, |database| database.add_kernels()),
        Pass::new(PASS_WORKLOADS, |database| database.add_workloads()),
    ])
}
