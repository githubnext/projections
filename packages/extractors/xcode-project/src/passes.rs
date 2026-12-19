//! Passes: the steps that turn a revision's Xcode projects into the extraction. [`defaults`] is the `xcode-modules`
//! built-in; an extension is the defaults with passes of its own put before or after a named one, or one replaced.

use crate::Xcode;
use projections_extractor_sdk::passes;

/// Reads the inputs and each `.xcodeproj` ([`Xcode::options`], [`Xcode::projects`]).
pub const PASS_PROJECTS: &str = "projects";
/// Finds each target with its module, the targets it depends on and links, the package products it uses and what its
/// sources import ([`Xcode::targets`]).
pub const PASS_TARGETS: &str = "targets";
/// Reads each project's `Package.resolved` and merges their pins ([`Xcode::pins`], [`Xcode::conflicts`]).
pub const PASS_PINS: &str = "pins";
/// Draws the targets and packages, each package the projects pin differently with each project's pin
/// ([`Xcode::graph`]).
pub const PASS_GRAPH: &str = "graph";
/// Says what the extraction couldn't read ([`Xcode::limitations`]): imports read from text, sources the revision lacks
/// and local packages outside the repository.
pub const PASS_LIMITATIONS: &str = "limitations";

/// The family of [`Xcode`]s, whatever context they borrow.
pub enum Xcodes {}

impl passes::State for Xcodes {
    type At<'c> = Xcode<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<Xcodes>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<Xcodes>;

/// The `xcode-modules` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_PROJECTS, |xcode| xcode.read_projects()),
        Pass::new(PASS_TARGETS, |xcode| xcode.find_targets()),
        Pass::new(PASS_PINS, |xcode| xcode.read_pins()),
        Pass::new(PASS_GRAPH, |xcode| xcode.draw()),
        Pass::new(PASS_LIMITATIONS, |xcode| xcode.note_limitations()),
    ])
}
