//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's routing conventions composed on
//! top of the built-in's default composition, through the public library alone, without changing the built-in. Its
//! macros are the example the README's "Extending" section shows.

use projections_extractor_laravel_routing::{Macro, Macros, Options, Pipeline, STAGE_READ, Stage, defaults, extract, read};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Map, Value, json};
use std::fs;

const WEB: &str = r#"<?php

use App\Http\Controllers\PageController;
use App\Http\Controllers\InvoiceController;
use Illuminate\Support\Facades\Route;

Route::get('/', [PageController::class, 'home'])->name('home');
Route::healthCheck();

Route::middleware('auth')->group(function () {
    Route::tenantResource('invoices', InvoiceController::class);
    Route::get('/_debug/routes', [PageController::class, 'routes']);
});
"#;

/// The team's macros: `Route::healthCheck()` is the health route every service has, and
/// `Route::tenantResource($name, $controller)` an API resource under the tenant's prefix, through its middleware.
fn macros() -> Macros {
    let mut macros = Macros::default();
    macros.define(
        "healthCheck",
        Macro::new(|_| Ok("Route::get('/up', \\App\\Http\\Controllers\\HealthController::class)->name('health');".into())),
    );
    macros.define(
        "tenantResource",
        Macro::new(|call| match (call.argument(0, "name"), call.argument(1, "controller")) {
            (Some(name), Some(controller)) => Ok(format!(
                "Route::prefix('t/{{tenant}}')->middleware('tenant')->apiResource({name}, {controller})->only(['index', 'show']);"
            )),
            _ => Err("tenantResource takes a name and a controller".into()),
        }),
    );
    macros
}

/// The team's routes under `/_debug` are local tooling, not its API.
fn without_debug() -> Stage {
    Stage::new("without-debug", |routing| {
        for application in &mut routing.applications {
            application.routes.retain(|route| !route.path.starts_with("/_debug/"));
        }
        Ok(())
    })
}

/// The conventions on top of the built-in: its read stage made with the team's macros, and a stage after it.
fn compose(options: &Options) -> Pipeline {
    defaults(options)
        .replace(STAGE_READ, read(macros()))
        .after(STAGE_READ, [without_debug()])
}

/// The entities `pipeline` draw of an application whose `routes/web.php` is `web`, by ID.
fn entities(compose: impl FnOnce(&Options) -> Pipeline, web: &str) -> Map<String, Value> {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("routes")).unwrap();
    fs::write(root.path().join("composer.json"), r#"{"require": {"laravel/framework": "^11.0"}}"#).unwrap();
    fs::write(root.path().join("routes/web.php"), web).unwrap();
    let definition = json!({"id": "routes", "extractor": "laravel-routes", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(repository_files(root.path()).unwrap());
    let extraction = testing::extract(&cx, |cx| extract(cx, compose)).unwrap();
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entity| (entity["id"].as_str().unwrap().to_owned(), entity.clone()))
        .collect()
}

fn unresolved(entities: &Map<String, Value>) -> Vec<&str> {
    entities
        .keys()
        .filter(|id| id.starts_with("unresolved:"))
        .map(String::as_str)
        .collect()
}

#[test]
fn a_teams_routing_conventions_compose_on_the_default() {
    let built_in = entities(defaults, WEB);
    let extended = entities(compose, WEB);

    // The built-in can't know the macros: both calls are unresolved, and the debug route is listed.
    assert_eq!(unresolved(&built_in).len(), 2, "{:?}", built_in.keys());
    assert!(built_in.contains_key("route:/_debug/routes GET|HEAD"), "{:?}", built_in.keys());
    assert!(unresolved(&extended).is_empty(), "{:?}", extended.keys());
    assert!(!extended.contains_key("route:/_debug/routes GET|HEAD"), "{:?}", extended.keys());

    let health = &extended["route:/up GET|HEAD"];
    assert_eq!(
        health["data"]["signature"],
        "App\\Http\\Controllers\\HealthController as health middleware [web]"
    );
    assert_eq!(health["evidence"][0]["location"]["line"], 8);
    let invoices = &extended["route:/t/{tenant}/invoices/{invoice} GET|HEAD"];
    assert_eq!(
        invoices["data"]["signature"],
        "App\\Http\\Controllers\\InvoiceController@show as invoices.show middleware [web, auth, tenant]"
    );
    assert!(
        extended.contains_key("route:/t/{tenant}/invoices GET|HEAD"),
        "{:?}",
        extended.keys()
    );
    assert!(!extended.contains_key("route:/t/{tenant}/invoices POST"), "{:?}", extended.keys());

    // Everything else the built-in draws is there, as the built-in draws it.
    for (id, entity) in built_in
        .iter()
        .filter(|(id, _)| !id.starts_with("unresolved:") && *id != "route:/_debug/routes GET|HEAD")
    {
        assert_eq!(extended.get(id), Some(entity), "{id}");
    }
}

#[test]
fn a_macro_that_cant_expand_is_listed_at_its_call() {
    let web = "<?php\nRoute::healthCheck();\nRoute::tenantResource('invoices');\nRoute::healthCheck()->name('up');\nRoute::broken();\n";
    let mut broken = macros();
    broken.define("broken", Macro::new(|_| Ok("Route::get('/a', ".into())));
    let extended = entities(|options| compose(options).replace(STAGE_READ, read(broken)), web);
    let reasons: Vec<(u64, &str)> = extended
        .values()
        .filter(|entity| entity["kind"] == "unresolved")
        .map(|entity| {
            (
                entity["evidence"][0]["location"]["line"].as_u64().unwrap(),
                entity["data"]["reason"].as_str().unwrap(),
            )
        })
        .collect();
    assert!(
        reasons.contains(&(3, "tenantResource takes a name and a controller")),
        "{reasons:?}"
    );
    assert!(reasons.contains(&(4, "calls a method on what a macro declares")), "{reasons:?}");
    // PHP the reader can't parse is listed, at the call, with why.
    assert!(reasons.contains(&(5, "unexpected end of file")), "{reasons:?}");
    assert!(extended.contains_key("route:/up GET|HEAD"), "{:?}", extended.keys());
}

#[test]
fn a_macros_arguments_bind_by_name_as_php_binds_them() {
    let web = "<?php\nRoute::tenantResource(controller: \\App\\Http\\Controllers\\InvoiceController::class, name: 'invoices');\nRoute::tenantResource(...$resource);\n";
    let extended = entities(compose, web);
    let index = &extended["route:/t/{tenant}/invoices GET|HEAD"];
    assert_eq!(
        index["data"]["signature"],
        "App\\Http\\Controllers\\InvoiceController@index as invoices.index middleware [web, tenant]"
    );
    let spread: Vec<&Value> = extended.values().filter(|entity| entity["kind"] == "unresolved").collect();
    assert_eq!(spread.len(), 1, "{spread:?}");
    assert_eq!(spread[0]["evidence"][0]["location"]["line"], 3);
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "routes", "extractor": "laravel-routes", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| defaults(options).after("routes", [Stage::new("mine", |_| Ok(()))]))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a stage after `routes`")
            && error.contains("laravel-routes/applications, laravel-routes/read, laravel-routes/entities"),
        "{error}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "routes", "extractor": "laravel-routes", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| {
        defaults(options)
            .before(
                "laravel-routes/applications",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .after("routes", [Stage::new("mine", |_| Ok(()))])
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("a stage after `routes`, which it doesn't have"), "{error}");
}

#[test]
fn the_first_missing_stage_is_reported_and_cannot_be_left_out() {
    let composition = |options: &Options| {
        defaults(options)
            .replace("nope", Stage::new("mine", |_| Ok(())))
            .without("missing nope")
            .before("also-nope", vec![])
    };
    let checked = format!("{:#}", composition(&Options::default()).check().unwrap_err());
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "routes", "extractor": "laravel-routes", "inputs": {}});
    let cx = testing::context(root.path(), definition).with_files(vec![]);
    let error = extract(&cx, composition).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}

#[test]
fn a_route_reads_as_its_signature() {
    let built_in = entities(defaults, WEB);
    let home = &built_in["route:/ GET|HEAD"];
    assert_eq!(
        home["data"]["signature"],
        "App\\Http\\Controllers\\PageController@home as home middleware [web]"
    );
}
