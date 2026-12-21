//! Stages: the steps that turn a revision's what-if result into the extraction. [`defaults`] is the `azure-what-if`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::{Database, Options, Secrets, WhatIf, back_references};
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

/// The what-if stage ([`STAGE_WHAT_IF`]): the what-if result and compiled template `what_if` names, or `az` writes
/// ([`Options`]).
pub fn what_if(what_if: WhatIf) -> Stage {
    Stage::new(STAGE_WHAT_IF, move |database| database.read_what_if(&what_if))
}

/// The resources stage ([`STAGE_RESOURCES`]): each resource the changes leave, and those they delete, its values with
/// the properties `secrets` names replaced and the `back_references` ([`back_references`], with a team's own) left out.
pub fn resources(secrets: Secrets, back_references: Vec<String>) -> Stage {
    Stage::new(STAGE_RESOURCES, move |database| database.list_resources(&secrets, &back_references))
}

/// The containment stage ([`STAGE_CONTAINMENT`]): each resource inside its container.
pub fn containment() -> Stage {
    Stage::new(STAGE_CONTAINMENT, |database| database.contain())
}

/// The references stage ([`STAGE_REFERENCES`]): the resources joined by the resource IDs in their payloads, except
/// those in `back_references` ([`back_references`], with a team's own).
pub fn references_stage(back_references: Vec<String>) -> Stage {
    Stage::new(STAGE_REFERENCES, move |database| database.find_references(&back_references))
}

/// The dependencies stage ([`STAGE_DEPENDENCIES`]): the template's `dependsOn`.
pub fn dependencies() -> Stage {
    Stage::new(STAGE_DEPENDENCIES, |database| database.add_dependencies())
}

/// The `azure-what-if` built-in: its stages, in order, the what-if stage given [`Options`], and the resources and
/// references stages the built-in's rules: [`Secrets::default`] and [`back_references`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        what_if(options.what_if.clone()),
        resources(Secrets::default(), back_references()),
        containment(),
        references_stage(back_references()),
        dependencies(),
    ])
}
