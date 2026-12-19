//! Stages: the steps that turn a revision's Xcode projects into the extraction. [`defaults`] is the `xcode-modules`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::Xcode;
use projections_extractor_sdk::pipeline;

/// Reads the inputs and each `.xcodeproj` ([`Xcode::options`], [`Xcode::projects`]).
pub const STAGE_PROJECTS: &str = "xcode-modules/projects";
/// Finds each target with its module, the targets it depends on and links, the package products it uses and what its
/// sources import ([`Xcode::targets`]).
pub const STAGE_TARGETS: &str = "xcode-modules/targets";
/// Reads each project's `Package.resolved` and merges their pins ([`Xcode::pins`], [`Xcode::conflicts`]).
pub const STAGE_PINS: &str = "xcode-modules/pins";
/// Draws the targets and packages, each package the projects pin differently with each project's pin
/// ([`Xcode::graph`]).
pub const STAGE_GRAPH: &str = "xcode-modules/graph";
/// Says what the extraction couldn't read ([`Xcode::limitations`]): imports read from text, sources the revision lacks
/// and local packages outside the repository.
pub const STAGE_LIMITATIONS: &str = "xcode-modules/limitations";

/// The family of [`Xcode`]s, whatever context they borrow.
pub enum Xcodes {}

impl pipeline::State for Xcodes {
    type At<'c> = Xcode<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Xcodes>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Xcodes>;

/// The `xcode-modules` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_PROJECTS, |xcode| xcode.read_projects()),
        Stage::new(STAGE_TARGETS, |xcode| xcode.find_targets()),
        Stage::new(STAGE_PINS, |xcode| xcode.read_pins()),
        Stage::new(STAGE_GRAPH, |xcode| xcode.draw()),
        Stage::new(STAGE_LIMITATIONS, |xcode| xcode.note_limitations()),
    ])
}
