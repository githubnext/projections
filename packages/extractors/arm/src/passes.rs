//! Passes: the steps that turn a revision's what-if result into the extraction. [`defaults`] is the `azure-what-if`
//! built-in; an extension is the defaults with passes of its own put before or after a named one, or one replaced.

use crate::Database;
use projections_extractor_sdk::passes;

/// Reads the what-if result and the compiled template (`inputs.whatIfJsonPath`, or `az` with trust).
pub const PASS_WHAT_IF: &str = "what-if";
/// Lists the resources the deployment leaves, each with its change and safe values, and those it deletes.
pub const PASS_RESOURCES: &str = "resources";
/// Draws each resource inside its nearest listed ancestor, else its resource group.
pub const PASS_CONTAINMENT: &str = "containment";
/// Finds the references between resources from the resource IDs in their payloads.
pub const PASS_REFERENCES: &str = "references";
/// Marks the references the compiled template's `dependsOn` declares, and adds the dependencies it declares alone.
pub const PASS_DEPENDENCIES: &str = "dependencies";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl passes::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<Databases>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<Databases>;

/// The `azure-what-if` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_WHAT_IF, |database| database.read_what_if()),
        Pass::new(PASS_RESOURCES, |database| database.list_resources()),
        Pass::new(PASS_CONTAINMENT, |database| database.contain()),
        Pass::new(PASS_REFERENCES, |database| database.find_references()),
        Pass::new(PASS_DEPENDENCIES, |database| database.add_dependencies()),
    ])
}
