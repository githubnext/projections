//! The stages themselves ([`Stage`], [`Pipeline`]), a factory for each, and [`defaults`], the `kubernetes-resources`
//! built-in.

use crate::cluster::Cluster;
use crate::{Options, references};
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

/// The namespaces stage ([`STAGE_NAMESPACES`]): puts each namespace around the objects in it.
pub fn namespaces() -> Stage {
    reader(STAGE_NAMESPACES, references::namespaces)
}

/// The networking stage ([`STAGE_NETWORKING`]): refers each Ingress to its Services and Secrets, and each Service to the
/// workloads it selects.
pub fn networking() -> Stage {
    reader(STAGE_NETWORKING, references::networking)
}

/// The workloads stage ([`STAGE_WORKLOADS`]): refers each workload to the ConfigMaps, Secrets, volume claims and
/// ServiceAccount its pods run with.
pub fn workloads() -> Stage {
    reader(STAGE_WORKLOADS, references::workloads)
}

/// The scaling stage ([`STAGE_SCALING`]): refers each HorizontalPodAutoscaler to what it scales.
pub fn scaling() -> Stage {
    reader(STAGE_SCALING, references::scaling)
}

/// The access stage ([`STAGE_ACCESS`]): refers each role binding to its role and ServiceAccounts.
pub fn access() -> Stage {
    reader(STAGE_ACCESS, references::access)
}

/// The `kubernetes-resources` built-in: its stages, in order. `options` select the manifests the stages read, and none
/// of the stages takes a part of them; a composition takes them all the same, so a stage that comes to need one gets it
/// when it's made.
pub fn defaults(_options: &Options) -> Pipeline {
    Pipeline::from(vec![namespaces(), networking(), workloads(), scaling(), access()])
}
