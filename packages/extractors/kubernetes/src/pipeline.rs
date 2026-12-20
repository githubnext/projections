//! The stages themselves ([`Stage`], [`Pipeline`]) and [`defaults`], the `kubernetes-resources` built-in.

use crate::cluster::Cluster;
use crate::references;
use projections_extractor_sdk::pipeline;

/// Puts each namespace around the objects in it.
pub const STAGE_NAMESPACES: &str = "kubernetes-resources/namespaces";
/// Refers each Ingress to its Services and Secrets, and each Service to the workloads it selects.
pub const STAGE_NETWORKING: &str = "kubernetes-resources/networking";
/// Refers each workload to the ConfigMaps, Secrets, volume claims and ServiceAccount its pods run with.
pub const STAGE_WORKLOADS: &str = "kubernetes-resources/workloads";
/// Refers each HorizontalPodAutoscaler to what it scales.
pub const STAGE_SCALING: &str = "kubernetes-resources/scaling";
/// Refers each role binding to its role and ServiceAccounts.
pub const STAGE_ACCESS: &str = "kubernetes-resources/access";

/// One named step of a composition.
pub type Stage = pipeline::Stage<pipeline::Plain<Cluster>>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<pipeline::Plain<Cluster>>;

/// A stage named `name` that runs one of the built-in's readers of references.
fn reader(name: &str, read: fn(&mut Cluster)) -> Stage {
    Stage::new(name, move |cluster| {
        read(cluster);
        Ok(())
    })
}

/// The `kubernetes-resources` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        reader(STAGE_NAMESPACES, references::namespaces),
        reader(STAGE_NETWORKING, references::networking),
        reader(STAGE_WORKLOADS, references::workloads),
        reader(STAGE_SCALING, references::scaling),
        reader(STAGE_ACCESS, references::access),
    ])
}
