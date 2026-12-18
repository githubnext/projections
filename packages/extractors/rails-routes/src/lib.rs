//! Rails routes: the route table a Rails application's `config/routes.rb`
//! declares, read without running Ruby or booting the application.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md):
//! everything it extracts is the public `projections-extractor-rails-routing`
//! library, and its extraction is that library's default composition,
//! `extract(cx, defaults())`, as a custom extractor that composes its own
//! routing helpers on top runs it. This crate only describes it.

use anyhow::Result;
use projections_extractor_rails_routing::{defaults, extract};
use projections_extractor_sdk::{Context, Descriptor, Trust};
use serde_json::{Value, json};

pub const ID: &str = "rails-routes";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Rails routes",
        description: "Rails config/routes.rb: each route's verb, path, controller action and name",
        schema: "api/v0",
        renderer: "api",
        trust: Trust::None,
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({
            "routes": "Routes file or files; otherwise discovers each application's config/routes.rb",
            "inflections": "Inflections initializer; default config/initializers/inflections.rb beside config/routes.rb",
        }),
        template_inputs: None,
        template_execution: None,
        detects: &["config/routes.rb", "**/config/routes.rb"],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let routes = named(inputs, &["routes"]);
    let mut hints = if routes.is_empty() {
        under(
            ".",
            &[
                "**/config/routes.rb",
                "**/config/routes/**",
                "**/config/application.rb",
                "**/config/initializers/inflections.rb",
            ],
        )
    } else {
        // Each routes file, the files it draws from `config/routes/`, and its application's configuration.
        routes
            .iter()
            .flat_map(|path| {
                let config = parent(path);
                let mut hints = vec![path.clone()];
                hints.extend(under(&config, &["routes/**", "application.rb", "initializers/inflections.rb"]));
                hints
            })
            .collect()
    };
    hints.extend(named(inputs, &["inflections"]));
    hints
}

/// The default composition of the `rails-routing` library's passes.
pub fn collect(cx: &Context) -> Result<Value> {
    extract(cx, defaults())
}
