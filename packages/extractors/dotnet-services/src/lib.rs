//! The core of the `dotnet-di` built-in, public so a team composes its own dependency injection conventions on top of
//! it rather than fork it: the services a .NET application registers, read from its executed service collection, and
//! the constructor graph the container composes from them.
//!
//! The .NET helper (`projections-extractor-dotnet-support`) builds the application's host the way `dotnet ef` finds it
//! (or calls an explicit factory), without starting it, and reads its complete `IServiceCollection` by reflection, with
//! the application's own Microsoft.Extensions.DependencyInjection. It writes [`Facts`]: each [`Registration`] as the
//! container holds it (its service type, its key's stable identity and how C# writes it, its lifetime, and what it
//! binds the service to), and the [`TypeFacts`] of each service and implementation type (its names, namespace and
//! assembly, base types, interfaces, the attributes declared on it, and the public constructors of one the container
//! constructs). What a team's own conventions register (an `AddAcme…()` extension method, assembly scanning) is
//! already there, since it ran; a convention stage reads what it means from the same facts.
//!
//! The built-in is [`defaults`], a composition of named stages over a [`Collection`]: [`STAGE_REGISTRATIONS`] (each
//! service, registration and their link), [`STAGE_IMPLEMENTATIONS`] (each implementation type),
//! [`STAGE_DEPENDENCIES`] (each dependency of a constructed implementation, by the container's own constructor
//! selection over the services drawn so far) and [`STAGE_LIMITATIONS`]. A team's conventions are stages of its own,
//! put before, after or in place of these: a registration it adds before [`STAGE_DEPENDENCIES`]
//! ([`Collection::register`]) serves constructors as the collection's own do, and the dependencies a factory of its
//! own resolves are relationships it draws ([`Collection::derive`]). [`main`] runs a composition as an extractor.
//!
//! ```no_run
//! use projections_extractor_dotnet_services::{STAGE_DEPENDENCIES, Stage, defaults};
//!
//! fn main() -> std::process::ExitCode {
//!     // The team's message handlers: each implementation of its IHandler<T>, found by assembly scanning.
//!     let handlers = Stage::new("handlers", |collection| {
//!         let handlers: Vec<String> = collection
//!             .facts
//!             .types
//!             .iter()
//!             .filter(|(_, facts)| facts.implements("Acme.Messaging:Acme.Messaging.IHandler`1"))
//!             .map(|(id, _)| id.clone())
//!             .collect();
//!         for handler in handlers {
//!             let id = format!("handler:{handler}");
//!             let label = collection.type_label(&handler);
//!             collection.add_entity(&id, "handler", &label, serde_json::json!({}));
//!         }
//!         Ok(())
//!     });
//!     projections_extractor_dotnet_services::main(defaults().after(STAGE_DEPENDENCIES, [handlers]))
//! }
//! ```

mod collection;
mod constants;
mod facts;
mod pipeline;

pub use collection::{Collection, OrdinalKey, Registered, edge_id, implementation_id, ordinal, service_id};
pub use constants::{
    APP_CONFIGURATION, AUTHORITATIVE, DEPENDS_ON, DERIVED, EDGE_PREFIX, EXTRACTOR, FACTORY_BINDING, FACTORY_REGISTRATION, HOST_SETTINGS,
    IMPLEMENTATION, IMPLEMENTATION_PREFIX, IMPLEMENTS, INSTANCE_REGISTRATION, LIMITATIONS, REGISTRATION, REGISTRATION_RELATIONSHIP, SCHEMA,
    SERVICE, SERVICE_PREFIX, STAGE_DEPENDENCIES, STAGE_IMPLEMENTATIONS, STAGE_LIMITATIONS, STAGE_REGISTRATIONS, TYPE_REGISTRATION,
    UNCONSTRUCTABLE_IMPLEMENTATIONS, UNIDENTIFIED_KEYED_REGISTRATIONS, UNKEYED, VOCABULARY,
};
pub use facts::{Attribute, Binding, Factory, Facts, Parameter, Registration, TypeFacts};
pub use pipeline::{Pipeline, Stage, defaults, dependencies, implementations, limitations, registrations};

use anyhow::{Result, anyhow, ensure};
use projections_extractor_dotnet_support::{Contract, Read};
use projections_extractor_sdk::{Context, exported};
use serde_json::{Value, json};
use std::process::ExitCode;

/// What the helper reads for the composition: the built-in's service facts.
const CONTRACT: Contract = Contract {
    id: EXTRACTOR,
    schema: SCHEMA,
    composition: true,
    validate: |_| Ok(()),
};

/// Whether a definition with `inputs` runs the application, so requires `--trust`: unless it reads a snapshot.
pub fn requires_trust(inputs: &Value) -> bool {
    projections_extractor_dotnet_support::requires_trust(inputs)
}

/// The extraction `pipeline` draw from `facts`, for a definition with `inputs`: its entities and relationships in ID
/// order, and the vocabulary it declares.
pub fn build(facts: Facts, inputs: Value, pipeline: &Pipeline) -> Result<Value> {
    pipeline.check()?;
    let mut collection = Collection::new(facts, inputs);
    pipeline.run(&mut collection)?;
    let mut extraction = exported(collection.into_extraction(), SCHEMA)?;
    extraction["vocabularies"] = json!([VOCABULARY]);
    Ok(extraction)
}

/// The extraction `pipeline` draw from the services of the application the definition names, at the revision `cx`
/// examines, as the built-in reads it: a pre-exported snapshot (`inputs.snapshot`) as it is, and an empty extraction
/// for a revision without the project, assembly or snapshot the inputs name.
pub fn collect(cx: &Context, pipeline: Pipeline) -> Result<Value> {
    pipeline.check()?;
    if let Some(configuration) = cx.definition()["inputs"].get(APP_CONFIGURATION) {
        app_configuration(configuration)?;
    }
    match projections_extractor_dotnet_support::read(cx, &CONTRACT)? {
        Read::Facts(facts) => build(Facts::from_value(facts)?, cx.definition()["inputs"].clone(), &pipeline),
        Read::Extraction(mut extraction) => {
            extraction["vocabularies"] = json!([VOCABULARY]);
            Ok(extraction)
        }
    }
}

/// Runs `pipeline` as an extractor process: reads the request on stdin and writes the extraction on stdout (see
/// [`projections_extractor_sdk::main`]). The built-in is `main(defaults())`.
pub fn main(pipeline: Pipeline) -> ExitCode {
    projections_extractor_sdk::main_with(projections_extractor_sdk::Summaries::Messages, EXTRACTOR, |cx| {
        collect(cx, pipeline)
    })
}

/// Whether a configuration key is a host setting ([`HOST_SETTINGS`]), which `inputs.appConfiguration` refuses.
pub fn host_setting(key: &str) -> bool {
    HOST_SETTINGS.iter().any(|setting| setting.eq_ignore_ascii_case(key))
}

/// Checks `inputs.appConfiguration`: an object whose keys are configuration keys (`IdentityUrl`,
/// `ConnectionStrings:Catalog`) other than host settings, each a string.
pub fn app_configuration(configuration: &Value) -> Result<()> {
    let entries = configuration
        .as_object()
        .ok_or_else(|| anyhow!("inputs.{APP_CONFIGURATION} must be an object of configuration keys and string values"))?;
    for (key, value) in entries {
        ensure!(
            !key.trim().is_empty() && !key.contains('='),
            "inputs.{APP_CONFIGURATION} has an empty key or one with `=`: {key:?}"
        );
        ensure!(
            !host_setting(key),
            "inputs.{APP_CONFIGURATION}.{key} is a host setting, not the application's configuration; use inputs.environment for the environment"
        );
        ensure!(value.is_string(), "inputs.{APP_CONFIGURATION}.{key} must be a string");
    }
    Ok(())
}

#[cfg(test)]
mod tests;
