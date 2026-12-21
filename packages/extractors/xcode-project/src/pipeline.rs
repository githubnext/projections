//! Stages: the steps that turn a revision's Xcode projects into the extraction. [`defaults`] is the `xcode-modules`
//! built-in, made from the factories here; an extension is the defaults with stages of its own put before or after a
//! named one, or one replaced.

use crate::{Options, Xcode};
use projections_extractor_sdk::pipeline;

/// Reads each `.xcodeproj` ([`projects`], [`Xcode::projects`]).
pub const STAGE_PROJECTS: &str = "xcode-modules/projects";
/// Finds each target with its module, the targets it depends on and links, the package products it uses and what its
/// sources import ([`targets`], [`Xcode::targets`]).
pub const STAGE_TARGETS: &str = "xcode-modules/targets";
/// Reads each project's `Package.resolved` and merges their pins ([`pins`], [`Xcode::pins`], [`Xcode::conflicts`]).
pub const STAGE_PINS: &str = "xcode-modules/pins";
/// Draws the targets and packages, each package the projects pin differently with each project's pin ([`graph`],
/// [`Xcode::graph`]).
pub const STAGE_GRAPH: &str = "xcode-modules/graph";
/// Says what the extraction couldn't read ([`limitations`], [`Xcode::limitations`]): imports read from text, sources the
/// revision lacks and local packages outside the repository.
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

/// The projects stage ([`STAGE_PROJECTS`]): each `.xcodeproj` the directories `paths` name that the revision has, else
/// every one in it ([`Options::projects`]).
pub fn projects(paths: Option<Vec<String>>) -> Stage {
    Stage::new(STAGE_PROJECTS, move |xcode| xcode.read_projects(paths.as_deref()))
}

/// The targets stage ([`STAGE_TARGETS`]): every target, its module by `configuration`, and what its sources import when
/// `imports` asks ([`Options::configuration`], [`Options::imports`]).
pub fn targets(configuration: Option<String>, imports: bool) -> Stage {
    let options = Options {
        projects: None,
        configuration,
        imports,
    };
    Stage::new(STAGE_TARGETS, move |xcode| xcode.find_targets(&options))
}

/// The pins stage ([`STAGE_PINS`]): each project's `Package.resolved`, merged.
pub fn pins() -> Stage {
    Stage::new(STAGE_PINS, |xcode| xcode.read_pins())
}

/// The graph stage ([`STAGE_GRAPH`]): the targets and packages, and the modules they import when `imports` were read
/// ([`Options::imports`]).
pub fn graph(imports: bool) -> Stage {
    Stage::new(STAGE_GRAPH, move |xcode| xcode.draw(imports))
}

/// The limitations stage ([`STAGE_LIMITATIONS`]): what the extraction couldn't read, imports' limits when `imports` were
/// read ([`Options::imports`]).
pub fn limitations(imports: bool) -> Stage {
    Stage::new(STAGE_LIMITATIONS, move |xcode| xcode.note_limitations(imports))
}

/// The `xcode-modules` built-in: its stages, in order, each given its part of [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        projects(options.projects.clone()),
        targets(options.configuration.clone(), options.imports),
        pins(),
        graph(options.imports),
        limitations(options.imports),
    ])
}
