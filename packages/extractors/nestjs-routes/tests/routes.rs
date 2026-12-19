//! `orders/v1` and `v2` are a NestJS orders service a few changes apart (v2 adds `GET /api/orders/:id`); `monorepo` is
//! two applications and a shared library with the edge cases: array paths, header and URI versioning, a global prefix's
//! exclusions, `RouterModule` children, computed paths, versions and prefixes, and decorators in comments, strings,
//! templates and regular expressions. The expected routes below follow NestJS's own path building. The renderer
//! scenario's fixtures are the golden extractions; regenerate them with
//! `PROJECTIONS_UPDATE_GOLDEN=1 cargo test -p projections-extractor-nestjs-routes`.

use projections_extractor_nestjs_routes::{collect, descriptor, relevance};
use projections_extractor_sdk::testing::{self, golden};
use projections_extractor_sdk::{normalize_extraction, repository_files};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").canonicalize().unwrap()
}

fn extract(root: &Path, inputs: Value) -> Value {
    let files = repository_files(root).unwrap();
    let definition = json!({"id": "routes", "extractor": "nestjs-routes", "inputs": inputs});
    testing::extract(&testing::context(root, definition).with_files(files), collect).unwrap()
}

/// Each route's `METHOD path Controller.handler`, in ID order.
fn table(extraction: &Value) -> Vec<String> {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| entity["kind"] == "route")
        .map(|entity| {
            let data = &entity["data"];
            format!(
                "{} {} {}.{}",
                data["verbs"][0].as_str().unwrap(),
                data["path"].as_str().unwrap(),
                data["controller"].as_str().unwrap(),
                data["handler"].as_str().unwrap()
            )
        })
        .collect()
}

fn entity<'e>(extraction: &'e Value, id: &str) -> &'e Value {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entity| entity["id"] == id)
        .unwrap_or_else(|| panic!("no {id}"))
}

#[test]
fn a_handler_added_to_a_controller_is_a_route() {
    let before = extract(&fixtures().join("orders/v1"), json!({}));
    let after = extract(&fixtures().join("orders/v2"), json!({}));
    assert!(!table(&before).contains(&"GET /api/orders/:id OrdersController.findOne".to_owned()));
    let table = table(&after);
    assert_eq!(
        table,
        [
            // RouterModule gives AdminModule's controllers its path, under the global prefix.
            "GET /api/admin/reports/daily ReportsController.daily",
            "GET /api/admin/reports/export ReportsController.export",
            "GET /api/events/orders EventsController.orders",
            "GET /api/orders OrdersController.findAll",
            "POST /api/orders OrdersController.create",
            "DELETE /api/orders/:id OrdersController.remove",
            "GET /api/orders/:id OrdersController.findOne",
            "POST /api/orders/:id/cancel OrdersController.cancel",
            // URI versioning: the controller's version, an array of paths, and a handler's own versions.
            "GET /api/v1/customers CustomersController.findAll",
            "GET /api/v1/customers/:customerId/orders CustomersController.orders",
            "GET /api/v1/customers/list CustomersController.findAll",
            "GET /api/v2/customers/:customerId/orders CustomersController.orders",
            // Excluded from the global prefix.
            "GET /health HealthController.check",
        ]
    );
    let find = &entity(&after, "route:/api/orders/:id GET")["data"];
    assert_eq!(find["params"], json!(["id"]));
    assert_eq!(find["guards"], json!(["JwtAuthGuard"]));
    assert_eq!(find["parameters"], json!(["@Param('id', ParseUUIDPipe) id: string"]));
    let remove = &entity(&after, "route:/api/orders/:id DELETE")["data"];
    assert_eq!(remove["status"], 204);
    assert_eq!(remove["decorators"], json!(["@Roles('admin')"]));
    assert_eq!(entity(&after, "route:/api/events/orders GET")["data"]["decorator"], "Sse");
    // A comment, a string and a test file's controller are not routes.
    assert_eq!(before["metadata"]["controllers"].as_array().unwrap().len(), 4);
}

#[test]
fn edge_cases_are_read_as_nest_reads_them_or_listed_as_unresolved() {
    let extraction = extract(&fixtures().join("monorepo"), json!({}));
    let table = table(&extraction);
    // Header versioning: the version is beside the path, so two handlers can share it.
    let list = &entity(&extraction, "route:apps/storefront:/store/catalog GET version 2")["data"];
    assert_eq!(
        (list["handler"].as_str(), list["versioning"].as_str()),
        (Some("listV2"), Some("HEADER"))
    );
    for expected in [
        "SEARCH /store/catalog/search CatalogController.search",
        "ALL /store/catalog/legacy/*path CatalogController.legacy",
        "ALL /products/legacy/*path CatalogController.legacy",
        "GET /catalog/docs CatalogController.docs",
        "GET /store/products/docs CatalogController.docs",
        "GET /store/products/by-slug/:slug CatalogController.show",
        "GET /store/catalog/plain-template CatalogController.plain",
        // RouterModule children, URI versioning with VERSION_NEUTRAL, and a namespace import.
        "GET /console/users/accounts/:id UsersController.show",
        "GET /v1/console/users/accounts/:id UsersController.show",
        "GET /console/status ConsoleController.status",
        "GET /console/audit/recent AuditController.recent",
        "GET /ping PingController.ping",
        // Handlers inherited from the class a controller extends, unless it overrides them.
        "GET /tenants TenantsController.list",
        "DELETE /tenants/:id TenantsController.remove",
        "GET /tenants/:id TenantsController.one",
    ] {
        assert!(table.contains(&expected.to_owned()), "{expected}: {table:#?}");
    }
    // The first request method decorator wins; widgets and other frameworks' controllers aren't routes.
    assert!(
        !table
            .iter()
            .any(|row| row.starts_with("POST") || row.contains("Widget") || row.contains("OtherFramework"))
    );
    let reasons: Vec<&str> = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| entity["kind"] == "unresolved")
        .map(|entity| entity["data"]["reason"].as_str().unwrap())
        .collect();
    for reason in [
        "the path is computed",
        "the controller's path is computed",
        "the version is computed",
        "the global prefix is computed",
        "the routes are computed",
        "it is outside every application's directory",
    ] {
        assert!(reasons.contains(&reason), "{reason}: {reasons:?}");
    }
    let inherited = entity(&extraction, "route:apps/admin:/tenants/:id DELETE");
    assert_eq!(inherited["data"]["inheritedFrom"], "CrudController");
    assert_eq!(inherited["evidence"][0]["source"], "apps/admin/src/crud.controller.ts");
    assert!(entity(&extraction, "route:apps/admin:/tenants/:id GET")["data"]["inheritedFrom"].is_null());
    let docs = &entity(&extraction, "route:apps/storefront:/store/products/docs GET version 1")["data"];
    assert_eq!(docs["redirect"], json!({"url": "https://docs.example.com/catalog", "status": 301}));
    assert_eq!(extraction["metadata"]["unresolved"], 8);
}

#[test]
fn the_descriptor_reads_files_only_and_detects_controllers() {
    let descriptor = descriptor();
    assert_eq!((descriptor.schema, descriptor.renderer), ("api/v0", "api"));
    assert!(descriptor.detects.contains(&"**/*.controller.ts"));
    assert_eq!(relevance(&json!({})), ["**/*.ts", "**/*.mts", "**/*.cts"]);
    assert_eq!(relevance(&json!({"sources": ["apps/api/src"]})), ["apps/api/src"]);
}

#[test]
fn a_revision_without_controllers_is_absent() {
    let empty = tempfile::tempdir().unwrap();
    fs::create_dir_all(empty.path().join("src")).unwrap();
    fs::write(empty.path().join("src/main.ts"), "export const ready = true;\n").unwrap();
    assert_eq!(extract(empty.path(), json!({}))["presence"], "absent");
    assert_eq!(extract(&fixtures().join("orders/v1"), json!({}))["presence"], "present");
}

/// The `api` renderer's scenario fixtures are these revisions' extractions, as the runner normalizes them.
#[test]
fn the_api_renderer_scenario_is_this_extractor_s_output() {
    let renderer = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../renderers/api/fixtures");
    for (revision, name) in [("v1", "nestjs-before.json"), ("v2", "nestjs-after.json")] {
        let extraction = normalize_extraction(&extract(&fixtures().join("orders").join(revision), json!({}))).unwrap();
        golden(&renderer.join(name), &extraction);
    }
}
