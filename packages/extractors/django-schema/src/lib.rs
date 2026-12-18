//! Initialized Django application model registry.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md):
//! everything it extracts is the public `projections-extractor-django-models`
//! library, and its extraction is that library's default composition,
//! `collect(cx, defaults())`, as a custom extractor that composes its own
//! conventions on top runs it. This crate only describes it.

use anyhow::Result;
use projections_extractor_django_models::defaults;
use projections_extractor_sdk::{Context, Descriptor, Trust};
use serde_json::{Value, json};

pub const ID: &str = "django-schema";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Django schema",
        description: "Initialized Django application model registry",
        schema: "database/v0",
        renderer: "database",
        trust: Trust::WhenExecutingTools,
        access: projections_extractor_sdk::Access::Checkout,
        determinism: projections_extractor_sdk::Determinism::Environmental,
        inputs: json!({
            "settings": "Django settings module",
            "root": "The directory the Django project's packages are imported from, relative to the project (the one holding manage.py, for a project in a subdirectory); default the project's root",
            "apps": "The app labels whose tables to keep; default every installed app",
            "python": "Python interpreter with the project's dependencies, such as ./.venv/bin/python; default python3",
            "database": "Database alias whose backend gives column types; default default",
            "snapshot": "Pre-exported effective schema",
        }),
        template_inputs: Some(json!({"settings":"app.settings"})),
        template_execution: None,
        detects: &["**/models.py", "**/models/__init__.py"],
    }
}

pub fn requires_trust(inputs: &Value) -> bool {
    inputs.get("snapshot").is_none()
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let snapshot = named(inputs, &["snapshot"]);
    if !snapshot.is_empty() {
        return snapshot;
    }
    under_input(
        inputs,
        "root",
        &[
            "**/models.py",
            "**/models/**",
            "**/migrations/**",
            "**/settings*.py",
            "**/settings/**",
            "**/apps.py",
        ],
    )
}

/// The programs this extractor runs with `inputs`, which `projections doctor` and `explore` check are installed.
pub fn programs(inputs: &Value) -> Vec<projections_extractor_sdk::Program> {
    if inputs.get("snapshot").is_some() {
        return Vec::new();
    }
    vec![projections_extractor_sdk::Program::named(
        inputs,
        "python",
        "python3",
        "install Python 3 (https://www.python.org/downloads/) with the project's Django",
    )]
}

/// The default composition of the `django-models` library's passes.
pub fn collect(cx: &Context) -> Result<Value> {
    projections_extractor_django_models::collect(cx, defaults())
}
