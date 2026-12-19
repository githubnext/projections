//! Stages: the steps that turn the server a definition names into the extraction. [`defaults`] is the
//! `mcp-server` built-in; an extension is the defaults with stages of its own put before or after a named one, or
//! one replaced.

use crate::Results;
use projections_extractor_sdk::pipeline;

/// Reads how the definition starts the server ([`Results::launch`]).
pub const STAGE_LAUNCH: &str = "mcp-server/launch";
/// Starts the server, once trusted, and lists its surface over stdio ([`Results::surface`]).
pub const STAGE_LIST: &str = "mcp-server/list";
/// Draws a declaration for each tool, resource, resource template and prompt ([`Results::entities`]).
pub const STAGE_ENTITIES: &str = "mcp-server/entities";

/// The family of [`Results`], whatever context they borrow.
pub enum Servers {}

impl pipeline::State for Servers {
    type At<'c> = Results<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Servers>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Servers>;

/// The `mcp-server` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_LAUNCH, |results| results.read_launch()),
        Stage::new(STAGE_LIST, |results| results.list()),
        Stage::new(STAGE_ENTITIES, |results| results.draw()),
    ])
}
