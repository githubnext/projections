//! openapi-spec's output, pinned: the extraction (or failure) and the diagnostics it writes for each fixture and input,
//! byte for byte, so a change to how it is built can prove its output unchanged.

use projections_extractor_openapi_spec::collect;
use projections_extractor_sdk::testing::Process;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// Compares `actual` with the file at `path`, byte for byte, or writes it there with `PROJECTIONS_UPDATE_GOLDEN=1`.
fn golden(path: &Path, actual: &str) {
    if std::env::var("PROJECTIONS_UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::write(path, actual).unwrap();
        return;
    }
    let expected =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}; set PROJECTIONS_UPDATE_GOLDEN=1 to write it", path.display()));
    assert!(
        expected == actual,
        "{} differs from the output; set PROJECTIONS_UPDATE_GOLDEN=1 to accept:\n{actual}",
        path.display()
    );
}

/// Pins what collecting `root` with `inputs` writes: the extraction as `<name>.json` (or the failure as `<name>.txt`),
/// and its diagnostics as `<name>.diagnostics.txt` when it has any.
fn check(name: &str, root: &Path, inputs: Value) {
    let goldens = fixtures().join("goldens");
    fs::create_dir_all(&goldens).unwrap();
    let mut files: Vec<String> = fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    let definition = json!({"id": "api", "extractor": "openapi-spec", "inputs": inputs});
    let cx = Process::new(root).context(root, definition).with_files(files);
    match collect(&cx).and_then(|extraction| cx.finish(extraction)) {
        Ok(extraction) => golden(
            &goldens.join(format!("{name}.json")),
            &format!("{}\n", serde_json::to_string_pretty(&extraction).unwrap()),
        ),
        Err(error) => golden(&goldens.join(format!("{name}.txt")), &format!("{error:#}\n")),
    }
    let diagnostics = cx.diagnostics();
    let file = goldens.join(format!("{name}.diagnostics.txt"));
    if !diagnostics.is_empty() || file.exists() {
        golden(&file, &diagnostics);
    }
}

/// A document that exercises what the fixtures don't: shared operationIds, a path item and response by `$ref`, a
/// `$ref` to another file, one to nothing and a cycle, webhooks, shared request bodies, enums, response headers,
/// security schemes and extensions on each kind of declaration, and integers beyond 64 bits.
fn mixed() -> String {
    let document = json!({
        "openapi": "3.1.0",
        "info": {"title": "Mixed", "version": "2.1.0"},
        "security": [{"key": []}],
        "paths": {
            "/a": {"get": {"operationId": "get", "x-internal": true, "x-acme-permission": "a.read", "responses": {}}},
            "/b": {"get": {"operationId": "get", "responses": {"200": {"$ref": "#/components/responses/Busy"}}}},
            "/c": {"$ref": "#/components/pathItems/c"},
            "/d": {"delete": {"deprecated": true, "security": [], "responses": {"204": {"description": "Gone."}}}},
            "/e": {"post": {
                "operationId": "create",
                "x-acme-limits": {"rate": 10},
                "security": [{"oauth": ["pets:write"]}, {}],
                "parameters": [
                    {"name": "limit", "in": "query", "schema": {"type": "integer", "default": 20, "maximum": BIG}},
                    {"$ref": "#/components/parameters/Trace"},
                    {"$ref": "other.yaml#/components/parameters/Remote"},
                ],
                "requestBody": {"$ref": "#/components/requestBodies/NewPet"},
                "responses": {
                    "201": {"description": "made", "headers": {"Location": {"schema": {"type": "string", "format": "uri"}}},
                        "content": {"application/json": {"schema": {"type": "object", "properties": {"id": {"type": "string", "format": "uuid"}}}}}},
                    "default": {"$ref": "#/components/responses/Missing"},
                },
            }},
            "x-ignored": {"get": {}},
        },
        "webhooks": {"newPet": {"post": {"x-lifecycle": "beta", "requestBody": {"content": {"application/json": {"schema": {"$ref": "#/components/schemas/Pet"}}}}}}},
        "components": {
            "pathItems": {"c": {"get": {"operationId": "getC", "x-lifecycle": "ga"}}},
            "parameters": {"Trace": {"name": "X-Trace", "in": "header", "x-acme-permission": "trace", "schema": {"type": "string", "pattern": "^[a-f0-9]+$"}}},
            "requestBodies": {"NewPet": {"required": true, "x-lifecycle": "beta", "content": {"application/json": {"schema": {"$ref": "#/components/schemas/Pet"}}}}},
            "responses": {
                "Busy": {"description": "busy", "x-acme-retry": "true", "headers": {"Retry-After": {"schema": {"type": "integer"}}}},
                "Loop": {"$ref": "#/components/responses/Loop"},
            },
            "schemas": {
                "Pet": {"type": "object", "x-lifecycle": "beta", "required": ["id"], "properties": {
                    "id": {"type": "string", "x-acme-permission": "owner"},
                    "tag": {"type": ["string", "null"], "x-acme-limits": {"to": [BIG]}},
                }},
                "Owner": {"type": ["object", "null"], "properties": {"name": {"type": "string"}}},
                "Status": {"type": "string", "enum": ["available", "sold", 7], "x-acme-permission": "10"},
                "Cycle": {"$ref": "#/components/schemas/Cycle"},
            },
            "securitySchemes": {
                "key": {"type": "apiKey", "in": "header", "name": "X-API-Key", "x-acme-owner": "platform"},
                "oauth": {"type": "oauth2", "flows": {"authorizationCode": {"authorizationUrl": "https://example.com/a", "tokenUrl": "https://example.com/t", "scopes": {"pets:write": "write"}}}},
            },
        },
    });
    serde_json::to_string_pretty(&document)
        .unwrap()
        .replace(&BIG.to_string(), "18446744073709551616")
}

/// A placeholder for an integer beyond 64 bits, which `json!` can't write.
const BIG: u64 = 4_242_424_242;

#[test]
fn openapi_spec_output_is_pinned() {
    let extensions = [json!(null), json!(["x-*"]), json!(["x-acme-*", "x-lifecycle"])];
    let names = ["", "-all-extensions", "-some-extensions"];
    for (directory, document, name) in [
        ("petstore/before", "openapi.yaml", "petstore-before"),
        ("petstore/after", "openapi.yaml", "petstore-after"),
        ("inventory/before", "swagger.yaml", "inventory-before"),
        ("inventory/after", "swagger.yaml", "inventory-after"),
        ("swagger", "swagger.json", "swagger"),
    ] {
        for (kept, suffix) in extensions.iter().zip(names) {
            let mut inputs = json!({"document": document});
            if !kept.is_null() {
                inputs["extensions"] = kept.clone();
            }
            check(&format!("{name}{suffix}"), &fixtures().join(directory), inputs);
        }
    }

    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    fs::write(root.join("mixed.json"), mixed()).unwrap();
    // YAML reads integers to 64 bits: the YAML copy's large one is within them (an out-of-range one fails, pinned too).
    let yaml = |big: &str| {
        format!(
            "# The mixed document, in YAML's JSON-compatible flow style.\n{}\n",
            mixed().replace("18446744073709551616", big)
        )
    };
    fs::write(root.join("mixed.yaml"), yaml("9007199254740993")).unwrap();
    fs::write(root.join("too-big.yaml"), yaml("18446744073709551616")).unwrap();
    fs::write(root.join("future.yaml"), "openapi: 4.0.0\n").unwrap();
    fs::write(root.join("package.json"), "{\"name\": \"pkg\"}").unwrap();
    fs::write(root.join("broken.json"), "{\"openapi\": ").unwrap();
    for (kept, suffix) in extensions.iter().zip(names) {
        for (document, name) in [("mixed.json", "mixed-json"), ("mixed.yaml", "mixed-yaml")] {
            let mut inputs = json!({"document": document});
            if !kept.is_null() {
                inputs["extensions"] = kept.clone();
            }
            check(&format!("{name}{suffix}"), root, inputs);
        }
    }
    check("too-big", root, json!({"document": "too-big.yaml"}));
    check("missing", root, json!({"document": "openapi.yaml"}));
    check("future", root, json!({"document": "future.yaml"}));
    check("not-openapi", root, json!({"document": "package.json"}));
    check("broken", root, json!({"document": "broken.json"}));
    check("bad-extensions", root, json!({"document": "mixed.json", "extensions": ["acme-*"]}));
}
