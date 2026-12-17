//! The passes ([`Pass`], [`Passes`]) and [`defaults`], the `dotnet-di` built-in.

use crate::collection::Collection;
use crate::constants::{
    LIMITATIONS, LIMITATIONS_KEY, PASS_DEPENDENCIES, PASS_IMPLEMENTATIONS, PASS_LIMITATIONS, PASS_REGISTRATIONS,
    UNCONSTRUCTABLE_IMPLEMENTATIONS,
};
use crate::facts::Binding;
use anyhow::{Result, bail};
use serde_json::json;

/// How a pass runs.
type Run = dyn Fn(&mut Collection) -> Result<()>;

/// One named step of a composition.
pub struct Pass {
    pub name: String,
    run: Box<Run>,
    /// What's wrong with the composition, for the pass that reports it, which no name finds.
    failure: Option<String>,
}

impl Pass {
    /// A pass named `name` that runs `run`.
    pub fn new(name: &str, run: impl Fn(&mut Collection) -> Result<()> + 'static) -> Self {
        Pass {
            name: name.to_owned(),
            run: Box::new(run),
            failure: None,
        }
    }

    /// Runs it over `collection`. Its failure is the extraction's, as it is.
    pub fn run(&self, collection: &mut Collection) -> Result<()> {
        (self.run)(collection)
    }
}

/// An ordered composition.
#[derive(Default)]
pub struct Passes(pub Vec<Pass>);

impl Passes {
    fn index(&self, name: &str) -> Option<usize> {
        self.0.iter().position(|pass| pass.failure.is_none() && pass.name == name)
    }

    /// The names of its passes, in order.
    pub fn names(&self) -> Vec<&str> {
        self.0
            .iter()
            .filter(|pass| pass.failure.is_none())
            .map(|pass| pass.name.as_str())
            .collect()
    }

    /// A pass that fails the composition before any other runs: it was to put a pass `place` (before, after, …) one
    /// named `name` it lacks, so no other pass's failure comes first.
    /// The first such failure stands: a later one doesn't replace it.
    fn missing(mut self, place: &str, name: &str) -> Self {
        if self.0.iter().any(|pass| pass.failure.is_some()) {
            return self;
        }
        let names = self.names().join(", ");
        let failure = format!("the composition was to run a pass {place} `{name}`, which it doesn't have; its passes are {names}");
        let message = failure.clone();
        let pass = Pass::new(&format!("missing {name}"), move |_| bail!("{message}"));
        self.0.insert(
            0,
            Pass {
                failure: Some(failure),
                ..pass
            },
        );
        self
    }

    /// Fails, saying what's wrong, when the composition names a pass it doesn't have: an extraction checks it before it
    /// reads anything, so no other failure comes first.
    pub fn check(&self) -> Result<()> {
        match self.0.iter().find_map(|pass| pass.failure.as_deref()) {
            Some(failure) => bail!("{failure}"),
            None => Ok(()),
        }
    }

    /// These passes with `add` inserted before the one named `name`. Without one, the composition fails when it runs,
    /// naming the passes it has.
    pub fn before(mut self, name: &str, add: impl IntoIterator<Item = Pass>) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("before", name);
        };
        self.0.splice(at..at, add);
        self
    }

    /// These passes with `add` inserted after the one named `name`. Without one, the composition fails when it runs.
    pub fn after(mut self, name: &str, add: impl IntoIterator<Item = Pass>) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("after", name);
        };
        self.0.splice(at + 1..at + 1, add);
        self
    }

    /// These passes with the one named `name` replaced by `with`. Without one, the composition fails when it runs.
    pub fn replace(mut self, name: &str, with: Pass) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("in place of", name);
        };
        self.0[at] = with;
        self
    }

    /// These passes without the one named `name`. Without one, the composition fails when it runs.
    pub fn without(mut self, name: &str) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("without", name);
        };
        self.0.remove(at);
        self
    }

    /// Runs each pass over `collection`, in order, stopping at the first that fails.
    /// A composition that names a pass it doesn't have fails first, wherever an extension put its own passes.
    pub fn run(&self, collection: &mut Collection) -> Result<()> {
        self.check()?;
        for pass in &self.0 {
            pass.run(collection)?;
        }
        Ok(())
    }
}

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
    Passes(vec![registrations(), implementations(), dependencies(), limitations()])
}
