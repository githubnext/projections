//! Stages: the steps that turn a revision's route files into the extraction. [`defaults`] is the `laravel-routes`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::{Macros, Options, Routing};
use projections_extractor_sdk::pipeline;

/// Finds the applications with route files ([`Routing::roots`]).
pub const STAGE_APPLICATIONS: &str = "laravel-routes/applications";
/// Reads each application's registration and route files with the team's macros its stage is made with ([`read`]).
pub const STAGE_READ: &str = "laravel-routes/read";
/// Draws each application's routes, middleware and unresolved declarations as entities.
pub const STAGE_ENTITIES: &str = "laravel-routes/entities";

/// The family of [`Routing`]s, whatever context they borrow.
pub enum Routings {}

impl pipeline::State for Routings {
    type At<'c> = Routing<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Routings>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Routings>;

/// The applications stage ([`STAGE_APPLICATIONS`]): the one `application` names ([`Options::application`]), or every
/// Laravel application with routes.
pub fn applications(application: Option<String>) -> Stage {
    Stage::new(STAGE_APPLICATIONS, move |routing| routing.find_applications(application.as_deref()))
}

/// The read stage ([`STAGE_READ`]): each application's routes, middleware and unresolved declarations, with the team's
/// `macros` (none for the built-in).
pub fn read(macros: Macros) -> Stage {
    Stage::new(STAGE_READ, move |routing| routing.read(&macros))
}

/// The entities stage ([`STAGE_ENTITIES`]): each application's routes and middleware as entities.
pub fn entities_stage() -> Stage {
    Stage::new(STAGE_ENTITIES, |routing| routing.draw())
}

/// The `laravel-routes` built-in: its stages, in order, the applications stage given [`Options::application`] and the
/// read stage no macros.
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        applications(options.application.clone()),
        read(Macros::default()),
        entities_stage(),
    ])
}
