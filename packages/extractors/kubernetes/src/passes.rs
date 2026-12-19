//! The passes themselves ([`Pass`], [`Passes`]) and [`defaults`], the `kubernetes-resources` built-in.

use crate::cluster::Cluster;
use crate::references;
use projections_extractor_sdk::passes;

/// Puts each namespace around the objects in it.
pub const PASS_NAMESPACES: &str = "namespaces";
/// Refers each Ingress to its Services and Secrets, and each Service to the workloads it selects.
pub const PASS_NETWORKING: &str = "networking";
/// Refers each workload to the ConfigMaps, Secrets, volume claims and ServiceAccount its pods run with.
pub const PASS_WORKLOADS: &str = "workloads";
/// Refers each HorizontalPodAutoscaler to what it scales.
pub const PASS_SCALING: &str = "scaling";
/// Refers each role binding to its role and ServiceAccounts.
pub const PASS_ACCESS: &str = "access";

/// One named step of a composition.
pub type Pass = passes::Pass<passes::Plain<Cluster>>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<passes::Plain<Cluster>>;

/// A pass named `name` that runs one of the built-in's readers of references.
fn reader(name: &str, read: fn(&mut Cluster)) -> Pass {
    Pass::new(name, move |cluster| {
        read(cluster);
        Ok(())
    })
}

/// The `kubernetes-resources` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        reader(PASS_NAMESPACES, references::namespaces),
        reader(PASS_NETWORKING, references::networking),
        reader(PASS_WORKLOADS, references::workloads),
        reader(PASS_SCALING, references::scaling),
        reader(PASS_ACCESS, references::access),
    ])
}
