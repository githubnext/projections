//! The core of the `django-schema` built-in, public so a team composes its own Django conventions on top of it rather
//! than fork it: the tables, columns, keys, indexes, constraints and relations of a Django project's initialized model
//! registry, as `database/v0`.
//!
//! The [helper](https://github.com/githubnext/projections/tree/main/packages/extractors/django-models/helper), run
//! with the project's own Python, calls `django.setup()` with database access blocked and writes the registry's
//! [`Facts`]: each concrete [`Model`] of the apps the inputs keep, with its [`Field`]s, [`Index`]es, [`Constraint`]s and
//! [`Relation`]s as Django resolves them, and the convention facts a team's conventions are made of: the model's class
//! and bases (its mixins), the names of its plain class attributes and of the `Meta` options it declares, its managers,
//! and each field's class, bases and the names of its options. The convention facts are structural, never values: a
//! running project can take any value from its settings, environment or secrets.
//!
//! The built-in is [`defaults`], a composition of named stages over a [`Schema`], each made by its factory:
//! [`tables_stage`] ([`STAGE_TABLES`]) draws each table, its columns and their own keys, [`constraints_stage`]
//! ([`STAGE_CONSTRAINTS`]) the keys, indexes and constraints a model declares, [`relations_stage`] ([`STAGE_RELATIONS`])
//! its foreign keys and [`metadata_stage`] ([`STAGE_METADATA`]) the metadata. None of them takes a setting: the
//! definition's inputs, read once into [`Options`], say how [`read`] runs the helper. A team's convention is a stage of its own that
//! reads the same facts: a custom field type, a soft-delete mixin, a table naming rule. [`main`] runs a composition as
//! an extractor.
//!
//! ```no_run
//! use projections_extractor_django_models::{STAGE_TABLES, Stage, column_id, defaults, table_id};
//! use serde_json::json;
//!
//! fn main() -> std::process::ExitCode {
//!     // `shop.fields.EncryptedTextField` columns hold ciphertext, and `SoftDeleteModel` tables keep deleted rows.
//!     let conventions = Stage::new("conventions", |schema| {
//!         for model in &schema.facts.models {
//!             for field in model.fields.iter().filter(|field| field.is_a("shop.fields.EncryptedTextField")) {
//!                 if let Some(column) = schema.graph.entity(&column_id(&model.table, &field.column)) {
//!                     column["data"]["encrypted"] = json!(true);
//!                 }
//!             }
//!             if model.inherits("shop.models.SoftDeleteModel") {
//!                 if let Some(table) = schema.graph.entity(&table_id(&model.table)) {
//!                     table["data"]["softDelete"] = json!("deleted_at");
//!                 }
//!             }
//!         }
//!         Ok(())
//!     });
//!     projections_extractor_django_models::main(|options| defaults(options).after(STAGE_TABLES, [conventions]))
//! }
//! ```

mod constants;
mod facts;
mod options;
mod pipeline;
mod run;
mod schema;

pub use constants::{
    AUTHORITATIVE, AUTHORITY, COLUMN, CONSTRAINS, CONSTRAINT, CONTAINS, EVIDENCE, EXTRACTOR, FACTS_VERSION, FOREIGN_KEY, FRAMEWORK,
    LIMITATIONS, REFERENCES, RELATION, SCHEMA, STAGE_CONSTRAINTS, STAGE_METADATA, STAGE_RELATIONS, STAGE_TABLES, TABLE,
};
pub use facts::{Constraint, Deconstructed, Facts, Field, Index, Model, Pair, Relation, Target};
pub use options::{Options, options};
pub use pipeline::{
    Pipeline, Stage, column, constraints, constraints_stage, defaults, metadata, metadata_stage, relations, relations_stage, table, tables,
    tables_stage,
};
pub use run::{Read, read, settings_exist};
pub use schema::{Graph, Schema, column_id, constraint_id, edge_id, identity, table_id};

use anyhow::Result;
use projections_extractor_sdk::Context;
use serde_json::Value;
use std::process::ExitCode;

/// The extraction `pipeline` draw from `facts`.
pub fn build(facts: Facts, pipeline: &Pipeline) -> Result<Value> {
    let mut schema = Schema::new(facts);
    pipeline.run(&mut schema)?;
    schema.into_extraction()
}

/// The extraction `compose(options)` draws from the model registry of the Django project the definition names, at the
/// revision `cx` examines, as the built-in reads it, the definition's inputs read into [`Options`] first: a pre-exported
/// snapshot ([`Options::snapshot`]) as it is, and an empty extraction for a revision without the settings module.
pub fn collect(cx: &Context, compose: impl FnOnce(&Options) -> Pipeline) -> Result<Value> {
    let options = options(cx.definition())?;
    let pipeline = compose(&options);
    pipeline.check()?;
    match read(cx, &options)? {
        Read::Extraction(extraction) => Ok(extraction),
        Read::Facts(facts) => build(Facts::from_value(facts)?, &pipeline),
    }
}

/// Runs `compose(options)` as an extractor process: reads the request on stdin and writes the extraction on stdout
/// (see [`projections_extractor_sdk::main`]). The built-in is `main(defaults)`.
pub fn main(compose: impl FnOnce(&Options) -> Pipeline) -> ExitCode {
    projections_extractor_sdk::main_with(projections_extractor_sdk::Summaries::Messages, EXTRACTOR, |cx| collect(cx, compose))
}

#[cfg(test)]
mod tests;
