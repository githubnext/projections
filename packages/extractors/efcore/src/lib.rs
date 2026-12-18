//! The core of the `efcore-schema` built-in, public so a team composes its own EF Core conventions on top of it rather
//! than fork it: the tables, columns, keys, indexes, check constraints and foreign keys of an application's EF Core
//! model, as `database/v0`.
//!
//! The .NET helper (`projections-extractor-dotnet-support`) finds the application's `DbContext` the way `dotnet ef`
//! finds it (or calls an explicit factory), without starting the application, and reads its design-time model and
//! relational model by reflection, with the application's own EF Core. It writes [`Facts`]: each [`Table`] with its
//! [`Column`]s, [`Key`]s, [`Index`]es, [`Check`]s and [`ForeignKey`]s as EF Core maps them, and the convention facts a
//! team's conventions are made of: the properties each column maps ([`Mapping`]: the entity type that declares it, its
//! CLR type, whether it is a shadow property, its value converter, its attributes and annotation keys), and each
//! [`EntityType`] (its CLR type's [`TypeFacts`], its base, discriminator property, owner, whether it has a query filter,
//! and its annotation keys). The convention facts are structural: names and types, never a value the application can
//! take from its configuration, environment or secrets.
//!
//! The built-in is [`defaults`], a composition of named passes over a [`Schema`]: [`PASS_TABLES`] draws each table
//! and its columns, [`PASS_KEYS`] its keys, [`PASS_INDEXES`] its indexes, [`PASS_CHECKS`] its check constraints,
//! [`PASS_RELATIONS`] its foreign keys and [`PASS_LIMITATIONS`] the metadata. A team's convention is a pass of its own
//! that reads the same facts: an owned type's columns, a value converter, a shadow tenant key, a soft-delete filter.
//! [`main`] runs a composition as an extractor.
//!
//! ```no_run
//! use projections_extractor_efcore::{PASS_TABLES, Pass, column_id, defaults};
//! use serde_json::json;
//!
//! fn main() -> std::process::ExitCode {
//!     // A column the team's `MoneyConverter` stores is an amount in minor units.
//!     let money = Pass::new("money", |schema| {
//!         for table in &schema.facts.tables {
//!             for column in &table.columns {
//!                 let converted = column.mappings.iter().any(|mapping| mapping.converter.as_deref() == Some("Shop:Shop.MoneyConverter"));
//!                 if converted && let Some(entity) = schema.graph.entity(&column_id(&table.id(), &column.name)) {
//!                     entity["data"]["money"] = json!("minor units");
//!                 }
//!             }
//!         }
//!         Ok(())
//!     });
//!     projections_extractor_efcore::main(defaults().after(PASS_TABLES, [money]))
//! }
//! ```

mod constants;
mod facts;
mod passes;
mod schema;

pub use constants::{
    AUTHORITATIVE, CHECK_CONSTRAINT, COLUMN, CONSTRAINT, CONTAINS, EDGE_PREFIX, EXTRACTOR, INDEX, INDEX_COLUMN, KEY_COLUMN, LIMITATION,
    PASS_CHECKS, PASS_INDEXES, PASS_KEYS, PASS_LIMITATIONS, PASS_RELATIONS, PASS_TABLES, PRIMARY_KEY, RELATION, SCHEMA, TABLE,
    TABLE_PREFIX, UNIQUE_KEY,
};
pub use facts::{Attribute, Check, Column, EntityType, Facts, ForeignKey, Index, Key, Mapping, Ownership, Table, TableName, TypeFacts};
pub use passes::{Pass, Passes, checks, defaults, indexes, keys, limitations, relations, tables};
pub use schema::{Graph, Schema, column_id, edge_id, json_string, ordinal, part_id, table_id};

use anyhow::{Result, ensure};
use projections_extractor_dotnet_support::{Contract, Read};
use projections_extractor_sdk::{Context, array, exported};
use serde_json::Value;
use std::process::ExitCode;

/// What the helper reads for the composition: the built-in's EF Core facts.
const CONTRACT: Contract = Contract {
    id: EXTRACTOR,
    schema: SCHEMA,
    composition: true,
    validate,
};

/// Whether a definition with `inputs` runs the application, so requires `--trust`: unless it reads a snapshot.
pub fn requires_trust(inputs: &Value) -> bool {
    projections_extractor_dotnet_support::requires_trust(inputs)
}

/// Checks a `database/v0` extraction as the built-in writes one: every column has a string `data.type`.
pub fn validate(value: &Value) -> Result<()> {
    for node in array(&value["entities"], "entities")? {
        if node["kind"] == COLUMN {
            ensure!(node["data"]["type"].is_string(), "Every EF Core column must have data.type");
        }
    }
    Ok(())
}

/// The extraction `passes` draw from `facts`.
pub fn build(facts: Facts, passes: &Passes) -> Result<Value> {
    let mut schema = Schema::new(facts);
    passes.run(&mut schema)?;
    let extraction = exported(schema.into_extraction(), SCHEMA)?;
    validate(&extraction)?;
    Ok(extraction)
}

/// The extraction `passes` draw from the EF Core model of the application the definition names, at the revision `cx`
/// examines, as the built-in reads it: a pre-exported snapshot (`inputs.snapshot`) as it is, and an empty extraction
/// for a revision without the project, assembly or snapshot the inputs name.
pub fn collect(cx: &Context, passes: Passes) -> Result<Value> {
    match projections_extractor_dotnet_support::read(cx, &CONTRACT)? {
        Read::Facts(facts) => build(Facts::from_value(facts)?, &passes),
        Read::Extraction(extraction) => Ok(extraction),
    }
}

/// Runs `passes` as an extractor process: reads the request on stdin and writes the extraction on stdout (see
/// [`projections_extractor_sdk::main`]). The built-in is `main(defaults())`.
pub fn main(passes: Passes) -> ExitCode {
    projections_extractor_sdk::main(EXTRACTOR, |cx| collect(cx, passes))
}

#[cfg(test)]
mod tests;
