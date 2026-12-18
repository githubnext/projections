//! Django migrations: the schema a Django project's or library's committed migrations build, read without running
//! Python or a database.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md): everything it extracts is the public
//! `projections-extractor-django` library, and its extraction is that library's default composition,
//! `extract(cx, defaults())`, as a custom extractor that composes its own conventions on top runs it. This crate only
//! describes it.

use anyhow::Result;
use projections_extractor_django::{defaults, extract};
use projections_extractor_sdk::{Context, Descriptor, Trust};
use serde_json::{Value, json};

pub use projections_extractor_django::{Backend, DEFAULT_EXCLUDE, app_labels};

pub const ID: &str = "django-migrations";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Django migrations",
        description: "The schema a Django project's or library's committed migrations build: tables, columns, keys, indexes and constraints",
        schema: "database/v0",
        renderer: "database",
        trust: Trust::None,
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({
            "apps": "Globs of the app directories to read (the directories holding migrations/); default every app",
            "exclude": "Globs of app directories to leave out; default test, fixture, example and vendored directories",
            "userModel": "The model settings.AUTH_USER_MODEL names, as app_label.ModelName; default auth.User",
            "swappable": "Other swappable settings' models, as {\"SETTING\": \"app_label.ModelName\"}",
            "fields": "Custom field classes' Django field classes, as {\"package.fields.MoneyField\": \"DecimalField\"}",
            "backend": "The database backend whose column types are shown: postgresql (default), mysql or sqlite",
        }),
        template_inputs: None,
        template_execution: None,
        detects: &["**/migrations/0*.py"],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let apps = globs(inputs, &["apps"]);
    if apps.is_empty() {
        return under(".", &["**/migrations/*.py"]);
    }
    apps.iter().flat_map(|app| under(app, &["migrations"])).collect()
}

/// The default composition of the `django` library's passes.
pub fn collect(cx: &Context) -> Result<Value> {
    extract(cx, defaults())
}
