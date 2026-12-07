//! Phoenix routes: the route table a Phoenix application's router declares,
//! read without Elixir, Mix or compiling the application.
//!
//! The router's macros are evaluated as `Phoenix.Router` evaluates them, so
//! scopes, `pipe_through`, `resources` (with `only:`, `except:`, singletons and
//! nesting), `live`, `live_session` and `forward` expand to the routes
//! `mix phx.routes` prints, each with the pipelines it goes through. Anything
//! that needs the compiled application (another library's route macros,
//! computed arguments) is listed as unresolved rather than guessed.

mod build;
mod router;

pub use build::{entities, signature};
pub use router::{LiveSession, Pipeline, Route, Router, Target, Unresolved, resource_name, routers, underscore};

use anyhow::{Result, bail, ensure};
use projections_extractor_elixir_support::parse;
use projections_extractor_sdk::{Context, Descriptor, Trust, strings};
use serde_json::{Value, json};

pub const ID: &str = "phoenix-routes";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Phoenix routes",
        description: "A Phoenix router: each route's verb, path, controller or LiveView action and pipelines",
        schema: "api/v0",
        renderer: "api",
        trust: Trust::None,
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({
            "router": "Router file or files; otherwise discovers each application's lib/<app>_web/router.ex",
        }),
        template_inputs: None,
        template_execution: None,
        detects: &["lib/*_web/router.ex", "**/lib/*_web/router.ex"],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let routers = named(inputs, &["router"]);
    if routers.is_empty() {
        under(".", &["**/lib/*_web/router.ex", "**/lib/*_web/router/**"])
    } else {
        routers
    }
}

const LIMITATIONS: [&str; 5] = [
    "The routes the router module declares, read statically: routes another library's macros add (live_dashboard and the like), routes built from computed values (a for loop over a literal list is expanded), and a forwarded plug's own routes are listed as unresolved or as their forward, not expanded.",
    "Conditions such as `if Application.compile_env(:app, :dev_routes)` are recorded as written, not evaluated: a route under one is listed with it. Routes in another macro's block are listed with that macro as their condition.",
    "Helper names are recorded where an `as:` option gives them, prefixed by their scopes'; Phoenix's default helper names aren't derived.",
    "Aliases are joined as the scopes write them; `alias` directives in the router module aren't expanded.",
    "Routes are listed by path, not in the order Phoenix matches them.",
];

/// Directories whose routers describe other applications: tests, fixtures, dependencies, build output.
const IGNORED: [&str; 10] = [
    "test",
    "tests",
    "fixtures",
    "examples",
    "vendor",
    "node_modules",
    "tmp",
    "deps",
    "_build",
    "priv",
];

/// The routers discovered without `inputs.router`, outside ignored folders.
const DISCOVERED: &str = "**/lib/*_web/router.ex";

/// Whether `path` is an application's router, `[<app>/]lib/<name>_web/router.ex`.
fn discovered(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    matches!(parts.as_slice(), [.., "lib", web, "router.ex"] if web.ends_with("_web") && web.len() > 4)
}

fn ignored(path: &str) -> bool {
    path.split('/').rev().skip(1).any(|segment| IGNORED.contains(&segment))
}

/// What a router's IDs are prefixed with: its application's directory (`apps/shop_web` for
/// `apps/shop_web/lib/shop_web/router.ex`, nothing at the root), and its file's name when it isn't `router.ex`. When
/// several routers read share one, each is prefixed with its module too.
pub fn application(path: &str) -> String {
    let (directory, file) = path.rsplit_once('/').unwrap_or(("", path));
    let root = match directory.rfind("/lib/") {
        Some(index) => &directory[..index],
        None if directory == "lib" || directory.starts_with("lib/") => "",
        None => directory,
    };
    let stem = file.strip_suffix(".ex").unwrap_or(file);
    match (root, stem) {
        (root, "router") => root.to_owned(),
        ("", stem) => stem.to_owned(),
        (root, stem) => format!("{root}/{stem}"),
    }
}

/// The router files to read: those selected, or every application's.
fn router_files(cx: &Context, files: &[String], definition: &Value) -> Result<Vec<String>> {
    let selected = match definition["inputs"].get("router") {
        Some(Value::String(path)) => vec![path.clone()],
        Some(value) => strings(value, "inputs.router")?,
        None => {
            let found: Vec<String> = files.iter().filter(|f| !ignored(f) && discovered(f)).cloned().collect();
            // A revision without any (before the application was added) has no routes.
            cx.subject_matches(DISCOVERED, &found)?;
            return Ok(found);
        }
    };
    ensure!(!selected.is_empty(), "inputs.router must name at least one router file");
    let mut present = Vec::new();
    for path in selected {
        // A revision before the router existed has no routes.
        if cx.subject_exists(&path)? {
            present.push(path);
        }
    }
    Ok(present)
}

/// The routers a file defines; an error when it defines none.
pub fn read(path: &str, source: &str) -> Result<Vec<Router>> {
    let found = routers(&parse(source, path)?, path);
    if found.is_empty() {
        bail!("{path} defines no Phoenix router: no module in it uses Phoenix.Router (or `use MyAppWeb, :router`)");
    }
    Ok(found)
}

pub fn collect(cx: &Context) -> Result<Value> {
    let (files, definition) = (cx.files()?, cx.definition());
    let mut read_routers = Vec::new();
    for path in router_files(cx, files, definition)? {
        let source = cx.read_source(&path)?;
        for router in read(&path, &source)? {
            read_routers.push((application(&path), path.clone(), router));
        }
    }
    // Routers that share an application (two in one `lib`, or two modules in one file) are told apart by module.
    let mut shared: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for (app, ..) in &read_routers {
        *shared.entry(app.as_str()).or_default() += 1;
    }
    let mut entities = Vec::new();
    let mut unresolved = 0;
    for (app, _, router) in &read_routers {
        let prefix = match (shared[app.as_str()], app.is_empty()) {
            (1, _) => app.clone(),
            (_, true) => router.module.clone(),
            (_, false) => format!("{app}/{}", router.module),
        };
        unresolved += router.unresolved.len();
        entities.extend(build::entities(&prefix, router));
    }
    let read_routers: Vec<Value> = read_routers
        .iter()
        .map(|(_, path, router)| json!({"router": path, "module": router.module}))
        .collect();
    if unresolved > 0 {
        cx.diagnose(&format!(
            "{unresolved} routing declarations weren't expanded; they are listed as unresolved entities"
        ));
    }
    Ok(json!({
        "protocolVersion": 0,
        "schema": "api/v0",
        "entities": entities,
        "relationships": [],
        "metadata": {
            "framework": "phoenix",
            "authority": "Phoenix router, evaluated statically by Projections",
            "routers": read_routers,
            "unresolved": unresolved,
            "limitations": LIMITATIONS,
        },
    }))
}

#[cfg(test)]
mod tests {
    use super::{application, discovered, ignored};

    #[test]
    fn finds_routers_and_names_their_applications() {
        assert!(discovered("lib/shop_web/router.ex"));
        assert!(discovered("apps/shop_web/lib/shop_web/router.ex"));
        assert!(!discovered("lib/_web/router.ex"));
        assert!(!discovered("lib/shop/router.ex"));
        assert!(ignored("deps/phoenix/lib/phoenix_web/router.ex"));
        assert!(!ignored("apps/shop_web/lib/shop_web/router.ex"));
        assert_eq!(application("lib/shop_web/router.ex"), "");
        assert_eq!(application("apps/shop_web/lib/shop_web/router.ex"), "apps/shop_web");
        assert_eq!(application("lib/shop_web/admin_router.ex"), "admin_router");
        assert_eq!(application("web/router.ex"), "web");
    }
}
