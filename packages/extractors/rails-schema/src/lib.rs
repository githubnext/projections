//! Rails schema: the tables, columns, keys, indexes and foreign keys a Rails application's `db/schema.rb` or
//! `db/structure.sql` declares, read without running the application or a database.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md): everything it extracts is the public
//! Ruby library `githubnext-projections-rails` (`packages/extractors/sdk-ruby/rails`), and its extraction is that
//! library's default composition, run by its program (`packages/extractors/sdk-ruby/cmd/rails-schema`) as a custom
//! extractor that composes its own conventions on top runs it. This crate describes it, reads a pre-exported snapshot,
//! which needs no Ruby, and runs the program.

use anyhow::Result;
use projections_extractor_ruby_support::program::{LAUNCHER, Program};
use projections_extractor_sdk::{Context, Descriptor, Diagnostic, Failed, database_extraction, fail, pre_exported_schema, text};
use serde_json::{Value, json};

pub const ID: &str = "rails-schema";
/// Whether it may run ecosystem tools or repository code with some inputs, which the catalog publishes as its `trust`.
pub const MAY_RUN_TOOLS: bool = false;

/// The built-in's program, which composes `GitHubNext::Projections::Rails::Schema`'s `defaults`. Interim, as the bridge
/// that runs it is (`.decisions/0102-built-ins-bundled-until-their-package-publishes.md`).
const PROGRAM: Program = Program {
    id: ID,
    libraries: &["rails/lib"],
    schema: "database/v0",
    validate,
};

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Rails schema",
        description: "Rails db/schema.rb or db/structure.sql: tables, columns, keys, indexes, foreign keys and enums",
        schema: "database/v0",
        renderer: "database",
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
        ..Descriptor::default()
    }
}

pub fn runs_tools(_inputs: &Value) -> bool {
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

/// The programs this extractor runs with `inputs`, which `projections doctor` and `explore` check are installed: the
/// machine's Ruby, which runs its program; none for a snapshot, which it reads itself.
pub fn programs(inputs: &Value) -> Vec<projections_extractor_sdk::Program> {
    if inputs.get("snapshot").is_some() {
        return Vec::new();
    }
    vec![projections_extractor_sdk::Program::fixed(
        LAUNCHER,
        "install Ruby 3.3 or newer (https://www.ruby-lang.org/en/downloads/) on PATH, which runs the built-in's program; only its standard library is used",
    )]
}

/// The default composition of the `githubnext-projections-rails` library's stages, run by its program; a snapshot is
/// read here, as the library reads it, so it needs no Ruby.
pub fn collect(cx: &Context) -> Result<Value> {
    if cx.definition()["inputs"].get("snapshot").is_some() {
        return snapshot(cx);
    }
    projections_extractor_ruby_support::program::run(cx, &PROGRAM)
}

/// The pre-exported schema `inputs.snapshot` names, failing as the library does.
fn snapshot(cx: &Context) -> Result<Value> {
    text(&cx.definition()["inputs"]["snapshot"], "inputs.snapshot").map_err(|error| {
        fail(
            "inputs.snapshot isn't a file's path: set it to the pre-exported schema's",
            Some(Diagnostic::new(format!("{error:#}"))),
        )
    })?;
    pre_exported_schema(cx, cx.definition()).map_err(|error| {
        // A failure added as context is found by the error, not by its chain.
        if error.downcast_ref::<Failed>().is_some() || error.chain().any(|cause| cause.is::<Failed>()) {
            return error;
        }
        fail(
            "The snapshot inputs.snapshot names isn't a database extraction: export it again",
            Some(Diagnostic::new(format!("{error:#}"))),
        )
    })
}

/// That every column has a type, as `database/v0` requires.
fn validate(value: &Value) -> Result<()> {
    database_extraction(value.clone()).map(|_| ())
}
