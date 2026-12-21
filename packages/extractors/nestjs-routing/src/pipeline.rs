//! Pipeline: the steps that turn a revision's TypeScript files into the extraction. [`defaults`] is the
//! `nestjs-routes` built-in; an extension is the defaults with stages of its own put before or after a named one, or
//! one replaced.

use crate::Routing;
use projections_extractor_sdk::pipeline;

/// Finds each TypeScript file to read and reads it.
pub const STAGE_FILES: &str = "nestjs-routes/files";
/// Scans each file for its imports, classes and the calls that configure an application.
pub const STAGE_SCAN: &str = "nestjs-routes/scan";
/// Reads the controllers and modules NestJS's decorators declare ([`Routing::packages`] names where they come from).
pub const STAGE_CONTROLLERS: &str = "nestjs-routes/controllers";
/// Finds each application, its global prefix and versioning, and the paths `RouterModule.register` gives modules.
pub const STAGE_APPLICATIONS: &str = "nestjs-routes/applications";
/// Resolves each controller's handlers to their routes, or lists them as unresolved.
pub const STAGE_ROUTES: &str = "nestjs-routes/routes";
/// Draws the routes and unresolved declarations as entities.
pub const STAGE_ENTITIES: &str = "nestjs-routes/entities";

/// The family of [`Routing`]s, whatever context they borrow.
pub enum Routings {}

impl pipeline::State for Routings {
    type At<'c> = Routing<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Routings>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Routings>;

/// The `nestjs-routes` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_FILES, |routing| routing.read_files()),
        Stage::new(STAGE_SCAN, |routing| routing.scan()),
        Stage::new(STAGE_CONTROLLERS, |routing| routing.read_controllers()),
        Stage::new(STAGE_APPLICATIONS, |routing| routing.configure()),
        Stage::new(STAGE_ROUTES, |routing| routing.resolve()),
        Stage::new(STAGE_ENTITIES, |routing| routing.draw()),
    ])
}
