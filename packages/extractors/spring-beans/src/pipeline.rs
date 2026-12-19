//! Stages: the steps that turn the bean model into the extraction. [`defaults`] is the `spring-di` built-in; an
//! extension is the defaults with stages of its own put before or after a named one, or one replaced or removed.

use crate::container::Container;
use projections_extractor_sdk::pipeline;

/// Keeps the beans the extraction draws ([`Container::select`]): the application's (or every bean, with
/// `inputs.include: all`), plus the beans they inject.
pub const STAGE_SELECT: &str = "spring-di/select";
/// Draws each kept bean's service, registration and implementation ([`Container::registrations`]).
pub const STAGE_REGISTRATIONS: &str = "spring-di/registrations";
/// Draws each kept bean's dependencies on the kept beans Spring chose ([`Container::dependencies`]).
pub const STAGE_DEPENDENCIES: &str = "spring-di/dependencies";
/// Writes the metadata and limitations ([`Container::describe`]).
pub const STAGE_METADATA: &str = "spring-di/metadata";

/// One named step of a composition.
pub type Stage = pipeline::Stage<pipeline::Plain<Container>>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<pipeline::Plain<Container>>;

/// The `spring-di` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_SELECT, |container| {
            container.select();
            Ok(())
        }),
        Stage::new(STAGE_REGISTRATIONS, |container| {
            container.registrations();
            Ok(())
        }),
        Stage::new(STAGE_DEPENDENCIES, |container| {
            container.dependencies();
            Ok(())
        }),
        Stage::new(STAGE_METADATA, |container| {
            container.describe();
            Ok(())
        }),
    ])
}
