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
//! The built-in is [`defaults`], a composition of named passes over a [`Schema`]: [`PASS_TABLES`] draws each table, its
//! columns and their own keys, [`PASS_CONSTRAINTS`] the keys, indexes and constraints a model declares,
//! [`PASS_RELATIONS`] its foreign keys and [`PASS_METADATA`] the metadata. A team's convention is a pass of its own that
//! reads the same facts: a custom field type, a soft-delete mixin, a table naming rule. [`main`] runs a composition as
//! an extractor.
//!
//! ```no_run
//! use projections_extractor_django_models::{PASS_TABLES, Pass, column_id, defaults, table_id};
//! use serde_json::json;
//!
//! fn main() -> std::process::ExitCode {
//!     // `shop.fields.EncryptedTextField` columns hold ciphertext, and `SoftDeleteModel` tables keep deleted rows.
//!     let conventions = Pass::new("conventions", |schema| {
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
//!     projections_extractor_django_models::main(defaults().after(PASS_TABLES, [conventions]))
//! }
//! ```

mod constants;
mod facts;
mod passes;
mod run;
mod schema;

pub use constants::{
    AUTHORITATIVE, AUTHORITY, COLUMN, CONSTRAINS, CONSTRAINT, CONTAINS, EVIDENCE, EXTRACTOR, FACTS_VERSION, FOREIGN_KEY, FRAMEWORK,
    LIMITATIONS, PASS_CONSTRAINTS, PASS_METADATA, PASS_RELATIONS, PASS_TABLES, REFERENCES, RELATION, SCHEMA, TABLE,
};
pub use facts::{Constraint, Deconstructed, Facts, Field, Index, Model, Pair, Relation, Target};
pub use passes::{Pass, Passes, column, constraints, defaults, metadata, relations, table, tables};
pub use run::{Read, read, settings_exist};
pub use schema::{Graph, Schema, column_id, constraint_id, edge_id, identity, table_id};

use anyhow::Result;
use projections_extractor_sdk::Context;
use serde_json::Value;
use std::process::ExitCode;

/// The extraction `passes` draw from `facts`.
pub fn build(facts: Facts, passes: &Passes) -> Result<Value> {
    let mut schema = Schema::new(facts);
    passes.run(&mut schema)?;
    schema.into_extraction()
}

/// The extraction `passes` draw from the model registry of the Django project the definition names, at the revision
/// `cx` examines, as the built-in reads it: a pre-exported snapshot (`inputs.snapshot`) as it is, and an empty
/// extraction for a revision without the settings module.
pub fn collect(cx: &Context, passes: Passes) -> Result<Value> {
    passes.check()?;
    match read(cx)? {
        Read::Extraction(extraction) => Ok(extraction),
        Read::Facts(facts) => build(Facts::from_value(facts)?, &passes),
    }
}

/// Runs `passes` as an extractor process: reads the request on stdin and writes the extraction on stdout (see
/// [`projections_extractor_sdk::main`]). The built-in is `main(defaults())`.
pub fn main(passes: Passes) -> ExitCode {
    projections_extractor_sdk::main(EXTRACTOR, |cx| collect(cx, passes))
}

#[cfg(test)]
mod tests;
