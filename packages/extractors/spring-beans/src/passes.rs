//! Passes: the steps that turn the bean model into the extraction. [`defaults`] is the `spring-di` built-in; an
//! extension is the defaults with passes of its own put before or after a named one, or one replaced or removed.

use crate::container::Container;
use projections_extractor_sdk::passes;

/// Keeps the beans the extraction draws ([`Container::select`]): the application's (or every bean, with
/// `inputs.include: all`), plus the beans they inject.
pub const PASS_SELECT: &str = "select";
/// Draws each kept bean's service, registration and implementation ([`Container::registrations`]).
pub const PASS_REGISTRATIONS: &str = "registrations";
/// Draws each kept bean's dependencies on the kept beans Spring chose ([`Container::dependencies`]).
pub const PASS_DEPENDENCIES: &str = "dependencies";
/// Writes the metadata and limitations ([`Container::describe`]).
pub const PASS_METADATA: &str = "metadata";

/// One named step of a composition.
pub type Pass = passes::Pass<passes::Plain<Container>>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<passes::Plain<Container>>;

/// The `spring-di` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_SELECT, |container| {
            container.select();
            Ok(())
        }),
        Pass::new(PASS_REGISTRATIONS, |container| {
            container.registrations();
            Ok(())
        }),
        Pass::new(PASS_DEPENDENCIES, |container| {
            container.dependencies();
            Ok(())
        }),
        Pass::new(PASS_METADATA, |container| {
            container.describe();
            Ok(())
        }),
    ])
}
