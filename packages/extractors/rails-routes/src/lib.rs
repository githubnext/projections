//! Rails routes: the route table a Rails application's `config/routes.rb` declares, read without running the
//! application or booting it.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md): everything it extracts is the public Ruby
//! library `githubnext-projections-rails` (`packages/extractors/sdk-ruby/rails`), and its extraction is that library's
//! default composition, run by its program (`packages/extractors/sdk-ruby/cmd/rails-routes`) as a custom extractor that
//! composes its own routing helpers on top runs it. This crate describes it and runs the program.

use anyhow::Result;
use projections_extractor_ruby_support::program::{LAUNCHER, Program};
use projections_extractor_sdk::{Context, Descriptor};
use serde_json::{Value, json};

pub const ID: &str = "rails-routes";
/// Whether it may run ecosystem tools or repository code with some inputs, which the catalog publishes as its `trust`.
pub const MAY_RUN_TOOLS: bool = false;

/// The built-in's program, which composes `GitHubNext::Projections::Rails::Routes`' `defaults`. Interim, as the bridge
/// that runs it is (`.decisions/0102-built-ins-bundled-until-their-package-publishes.md`).
const PROGRAM: Program = Program {
    id: ID,
    libraries: &["rails/lib"],
    schema: "api/v0",
    validate,
};

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Rails routes",
        description: "Rails config/routes.rb: each route's verb, path, controller action and name",
        schema: "api/v0",
        renderer: "api",
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({
            "routes": "Routes file or files; otherwise discovers each application's config/routes.rb",
            "inflections": "Inflections initializer; default config/initializers/inflections.rb beside config/routes.rb",
        }),
        template_inputs: None,
        template_execution: None,
        detects: &["config/routes.rb", "**/config/routes.rb"],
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

/// The programs this extractor runs, which `projections doctor` and `explore` check are installed: the machine's Ruby,
/// which runs its program.
pub fn programs(_inputs: &Value) -> Vec<projections_extractor_sdk::Program> {
    vec![projections_extractor_sdk::Program::fixed(
        LAUNCHER,
        "install Ruby 3.3 or newer (https://www.ruby-lang.org/en/downloads/) on PATH, which runs the built-in's program; only its standard library is used",
    )]
}

/// The default composition of the `githubnext-projections-rails` library's stages, run by its program.
pub fn collect(cx: &Context) -> Result<Value> {
    projections_extractor_ruby_support::program::run(cx, &PROGRAM)
}

/// An `api/v0` extraction has nothing to check beyond its envelope, which the bridge checks.
fn validate(_value: &Value) -> Result<()> {
    Ok(())
}
