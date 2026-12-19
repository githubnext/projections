//! The passes ([`Pass`], [`Passes`]) and [`defaults`], the `dotnet-di` built-in.

use crate::collection::Collection;
use crate::constants::{
    LIMITATIONS, LIMITATIONS_KEY, PASS_DEPENDENCIES, PASS_IMPLEMENTATIONS, PASS_LIMITATIONS, PASS_REGISTRATIONS,
    UNCONSTRUCTABLE_IMPLEMENTATIONS,
};
use crate::facts::Binding;
use projections_extractor_sdk::passes;
use serde_json::json;

/// One named step of a composition.
pub type Pass = passes::Pass<passes::Plain<Collection>>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<passes::Plain<Collection>>;

/// The registrations pass: draws each registration of the collection, in order ([`Collection::register`]).
pub fn registrations() -> Pass {
    Pass::new(PASS_REGISTRATIONS, |collection| {
        for registration in collection.facts.registrations.clone() {
            collection.register(registration)?;
        }
        Ok(())
    })
}

/// The implementations pass: draws the implementation type each drawn type or instance registration binds its service
/// to ([`Collection::implementation`]).
pub fn implementations() -> Pass {
    Pass::new(PASS_IMPLEMENTATIONS, |collection| {
        let bound: Vec<(String, String)> = collection
            .registered
            .iter()
            .filter_map(|registered| match registered.registration.binding()? {
                Binding::Type(implementation) | Binding::Instance(implementation) => {
                    Some((registered.id.clone(), implementation.to_owned()))
                }
                Binding::Factory(_) => None,
            })
            .collect();
        for (registration, implementation) in bound {
            collection.implementation(&registration, &implementation);
        }
        Ok(())
    })
}

/// The dependencies pass: draws what each drawn closed implementation type the container constructs depends on, through
/// the constructor it would call ([`Collection::constructor`], [`Collection::depend`]). Those it can't construct are
/// listed in `metadata.unconstructableImplementations`.
pub fn dependencies() -> Pass {
    Pass::new(PASS_DEPENDENCIES, |collection| {
        let mut unconstructable = vec![];
        for (id, implementation) in collection.constructed() {
            // An implementation that isn't drawn (a composition without `implementations`, or a pass removed it) has
            // no dependencies to draw.
            if !collection.has_entity(&id.0) {
                continue;
            }
            match collection.constructor(&implementation).map(<[_]>::to_vec) {
                Some(parameters) => collection.depend(&id.0, &parameters),
                // Only a type whose constructors the helper read can be told unconstructable.
                None if has_constructors(collection, &implementation) => unconstructable.push(implementation),
                None => {}
            }
        }
        if !unconstructable.is_empty() {
            collection
                .metadata
                .insert(UNCONSTRUCTABLE_IMPLEMENTATIONS.into(), json!(unconstructable));
        }
        Ok(())
    })
}

fn has_constructors(collection: &Collection, implementation: &str) -> bool {
    collection
        .facts
        .type_facts(implementation)
        .is_some_and(|facts| facts.constructors.is_some())
}

/// The limitations pass: says what the extraction always leaves out, in `metadata.limitations`.
pub fn limitations() -> Pass {
    Pass::new(PASS_LIMITATIONS, |collection| {
        collection.metadata.insert(LIMITATIONS_KEY.into(), json!(LIMITATIONS));
        Ok(())
    })
}

/// The `dotnet-di` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![registrations(), implementations(), dependencies(), limitations()])
}
