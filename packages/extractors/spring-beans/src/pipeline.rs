//! Stages: the steps that turn the bean model into the extraction. [`defaults`] is the `spring-di` built-in, made
//! from the factories here; an extension is the defaults with stages of its own put before or after a named one, or one replaced or removed.

use crate::container::Container;
use crate::options::{Include, Options, check_properties};
use projections_extractor_sdk::pipeline;
use std::collections::BTreeMap;

/// Keeps the beans the extraction draws ([`select`], [`Container::select`]): the application's (or every bean, with
/// `inputs.include: all`), plus the beans they inject.
pub const STAGE_SELECT: &str = "spring-di/select";
/// Draws each kept bean's service, registration and implementation ([`Container::registrations`]).
pub const STAGE_REGISTRATIONS: &str = "spring-di/registrations";
/// Draws each kept bean's dependencies on the kept beans Spring chose ([`Container::dependencies`]).
pub const STAGE_DEPENDENCIES: &str = "spring-di/dependencies";
/// Writes the metadata and limitations ([`metadata`], [`Container::describe`]).
pub const STAGE_METADATA: &str = "spring-di/metadata";

/// One named step of a composition.
pub type Stage = pipeline::Stage<pipeline::Plain<Container>>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<pipeline::Plain<Container>>;

/// The select stage ([`STAGE_SELECT`]): the beans `include` keeps ([`Options::include`]), plus the beans they inject.
pub fn select(include: Include) -> Stage {
    Stage::new(STAGE_SELECT, move |container| {
        container.select(include);
        Ok(())
    })
}

/// The registrations stage ([`STAGE_REGISTRATIONS`]): each kept bean's service, registration and implementation.
pub fn registrations() -> Stage {
    Stage::new(STAGE_REGISTRATIONS, |container| {
        container.registrations();
        Ok(())
    })
}

/// The dependencies stage ([`STAGE_DEPENDENCIES`]): each kept bean's dependencies on the kept beans Spring chose.
pub fn dependencies() -> Stage {
    Stage::new(STAGE_DEPENDENCIES, |container| {
        container.dependencies();
        Ok(())
    })
}

/// The metadata stage ([`STAGE_METADATA`]): the metadata and limitations, which beans `include` keeps and what the
/// effective `properties` override ([`Options::include`], [`Options::effective_properties`], checked as their inputs
/// are).
pub fn metadata(include: Include, properties: BTreeMap<String, String>) -> Stage {
    Stage::new(STAGE_METADATA, move |container| {
        check_properties(&properties, None)?;
        container.describe(include, &properties);
        Ok(())
    })
}

/// The `spring-di` built-in: its stages, in order, the select and metadata stages given their parts of [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        select(options.include),
        registrations(),
        dependencies(),
        metadata(options.include, options.effective_properties()),
    ])
}
