//! Rails schema: the tables, columns, keys, indexes and foreign keys a Rails application's `db/schema.rb` or
//! `db/structure.sql` declares, read without running Ruby or a database.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md): everything it extracts is the public
//! `projections-extractor-active-record` library, and its extraction is that library's default composition,
//! `extract(cx, defaults())`, as a custom extractor that composes its own conventions on top runs it. This crate only
//! describes it.

use anyhow::Result;
use projections_extractor_active_record::{defaults, extract};
use projections_extractor_sdk::{Context, Descriptor, Trust};
use serde_json::{Value, json};

pub use projections_extractor_active_record::{shown_type, sql_format};

pub const ID: &str = "rails-schema";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Rails schema",
        description: "Rails db/schema.rb or db/structure.sql: tables, columns, keys, indexes, foreign keys and enums",
        schema: "database/v0",
        renderer: "database",
        trust: Trust::None,
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({
            "schema": "Schema file (db/schema.rb, db/structure.sql or a database's db/<database>_schema.rb or db/<database>_structure.sql); otherwise discovers the application's schema files",
            "schemas": "Multiple schema files",
            "inflections": "Inflections initializer; default config/initializers/inflections.rb beside db/",
            "snapshot": "Pre-exported effective schema",
        }),
        template_inputs: None,
        template_execution: None,
        detects: &[
            "db/schema.rb",
            "**/db/schema.rb",
            "db/*_schema.rb",
            "**/db/*_schema.rb",
            "db/structure.sql",
            "**/db/structure.sql",
            "db/*_structure.sql",
            "**/db/*_structure.sql",
        ],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let snapshot = named(inputs, &["snapshot"]);
    if !snapshot.is_empty() {
        return snapshot;
    }
    let schemas = named(inputs, &["schema", "schemas"]);
    let mut hints = if schemas.is_empty() {
        under(
            ".",
            &[
                "**/db/*schema.rb",
                "**/db/*structure.sql",
                "**/config/application.rb",
                "**/config/initializers/inflections.rb",
            ],
        )
    } else {
        // Each schema file, and its application's configuration beside `db/`.
        schemas
            .iter()
            .flat_map(|path| {
                let application = parent(&parent(path));
                let mut hints = vec![path.clone()];
                hints.extend(under(
                    &application,
                    &["config/application.rb", "config/initializers/inflections.rb"],
                ));
                hints
            })
            .collect()
    };
    hints.extend(named(inputs, &["inflections"]));
    hints
}

/// The default composition of the `active-record` library's passes.
pub fn collect(cx: &Context) -> Result<Value> {
    extract(cx, defaults())
}
