//! Stages: the steps that turn a revision's what-if result into the extraction. [`defaults`] is the `azure-what-if`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::Database;
use projections_extractor_sdk::pipeline;

/// Reads the what-if result and the compiled template (`inputs.whatIfJsonPath`, or `az` with trust).
pub const STAGE_WHAT_IF: &str = "azure-what-if/what-if";
/// Lists the resources the deployment leaves, each with its change and safe values, and those it deletes.
pub const STAGE_RESOURCES: &str = "azure-what-if/resources";
/// Draws each resource inside its nearest listed ancestor, else its resource group.
pub const STAGE_CONTAINMENT: &str = "azure-what-if/containment";
/// Finds the references between resources from the resource IDs in their payloads.
pub const STAGE_REFERENCES: &str = "azure-what-if/references";
/// Marks the references the compiled template's `dependsOn` declares, and adds the dependencies it declares alone.
pub const STAGE_DEPENDENCIES: &str = "azure-what-if/dependencies";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// The `azure-what-if` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_WHAT_IF, |database| database.read_what_if()),
        Stage::new(STAGE_RESOURCES, |database| database.list_resources()),
        Stage::new(STAGE_CONTAINMENT, |database| database.contain()),
        Stage::new(STAGE_REFERENCES, |database| database.find_references()),
        Stage::new(STAGE_DEPENDENCIES, |database| database.add_dependencies()),
    ])
}
