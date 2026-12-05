//! A pet store's OpenAPI 3.0 YAML at two revisions, and an inventory's Swagger 2.0 JSON.
//!
//! `petstore/before` and `petstore/after` are one API before and after a
//! release that adds a status filter and lowers the page size limit on
//! `listPets`, replaces `updatePet` with `deletePet`, adds a property and an
//! enum value, changes a property's type and adds a security scheme. Their
//! extractions are goldens (`PROJECTIONS_UPDATE_GOLDEN=1` rewrites them) and
//! the api renderer's OpenAPI scenario.

use projections_extractor_openapi_spec::collect;
use projections_extractor_sdk::testing::{Process, golden};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn try_extract(directory: &str, document: &str) -> anyhow::Result<Value> {
    let root = fixtures().join(directory);
    let mut files: Vec<String> = std::fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    files.sort();
    let definition = json!({"id": "api", "extractor": "openapi-spec", "inputs": {"document": document}});
    let context = Process::new(&root).context(&root, definition).with_files(files);
    let extraction = context.finish(collect(&context)?)?;
    Ok(projections_engine::normalize(&extraction, "").unwrap())
}

fn extract(directory: &str, document: &str) -> Value {
    try_extract(directory, document).unwrap()
}

fn entity<'a>(extraction: &'a Value, id: &str) -> &'a Value {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("no entity {id}"))
}

fn signature<'a>(extraction: &'a Value, id: &str) -> &'a str {
    entity(extraction, id)["data"]["signature"].as_str().unwrap()
}

fn status(comparison: &Value, id: &str) -> String {
    comparison["changes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| {
            c["collection"] == "entities"
                && (c["after"].as_array().unwrap().iter().any(|a| a == id) || c["before"].as_array().unwrap().iter().any(|b| b == id))
        })
        .map_or_else(|| "unchanged".to_owned(), |c| c["status"].as_str().unwrap().to_owned())
}

#[test]
fn an_openapi_3_document_is_its_operations_schemas_and_security_schemes() {
    let base = extract("petstore/before", "openapi.yaml");
    let head = extract("petstore/after", "openapi.yaml");
    golden(&fixtures().join("petstore/before.expected.json"), &base);
    golden(&fixtures().join("petstore/after.expected.json"), &head);
    // The api renderer's OpenAPI scenario is this extraction pair.
    let scenario = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../renderers/api/fixtures");
    golden(&scenario.join("openapi-before.json"), &base);
    golden(&scenario.join("openapi-after.json"), &head);

    assert_eq!(base["schema"], "api/v0");
    assert_eq!(base["presence"], "present");
    assert_eq!(base["metadata"]["specification"], "OpenAPI");
    assert_eq!(base["metadata"]["specificationVersion"], "3.0.3");
    assert_eq!(base["metadata"]["version"], "1.0.0");

    // Operations: by operationId, else by method and path; labelled by method and path.
    let list = entity(&base, "operation:listPets");
    assert_eq!(list["kind"], "operation");
    assert_eq!(list["label"], "GET /pets");
    assert_eq!(list["data"]["path"], "/pets");
    assert_eq!(list["data"]["tags"], json!(["pets"]));
    assert_eq!(list["data"]["security"], json!(["petstore_auth(read:pets)"]));
    // A shared parameter and response read through their $refs; schemas read as their names.
    assert_eq!(
        signature(&base, "operation:listPets"),
        "listPets(query limit?: integer($int32, minimum: 1, maximum: 100) = 20) → 200: Pet[], default: Error"
    );
    assert_eq!(
        signature(&base, "operation:createPets"),
        "createPets(body: NewPet (application/json, application/xml)) → 201, default: Error"
    );
    // Path-item parameters apply to every operation under it.
    assert_eq!(
        signature(&base, "operation:showPetById"),
        "showPetById(path petId: string) → 200: Pet, 404: Error, default: Error"
    );
    // Without an operationId: identified by method and path, parameters by location.
    assert_eq!(
        signature(&base, "operation:POST /pets/{petId}/photo"),
        "(path petId: string, header X-Request-ID?: string($uuid), body?: { caption?: string(maxLength: 140), file: string($binary) } (multipart/form-data)) → 204"
    );

    // Schemas: an object's properties are members it contains; other schemas are type expressions.
    assert_eq!(signature(&base, "schema:Pet"), "object discriminated by petType");
    assert_eq!(signature(&base, "schema:Pet id"), "readonly id: integer($int64)");
    assert_eq!(signature(&base, "schema:Pet tag"), "tag?: string");
    let contains = base["relationships"].as_array().unwrap();
    assert!(
        contains
            .iter()
            .any(|r| r["kind"] == "contains" && r["from"] == "schema:Pet" && r["to"] == "schema:Pet id")
    );
    // allOf: referenced members are what it extends; inline members' properties are its own.
    assert_eq!(signature(&base, "schema:Dog"), "object extends Pet");
    assert_eq!(signature(&base, "schema:Dog bark"), "bark: \"quiet\" | \"loud\"");
    assert_eq!(signature(&base, "schema:Cat indoor"), "indoor?: boolean = true");
    assert!(base["entities"].as_array().unwrap().iter().all(|e| e["id"] != "schema:Dog id"));
    // oneOf, with its discriminator.
    assert_eq!(signature(&base, "schema:AnyPet"), "Cat | Dog discriminated by petType");
    assert_eq!(signature(&base, "schema:Status"), "\"available\" | \"pending\" | \"sold\"");
    assert_eq!(signature(&base, "security:petstore_auth"), "oauth2 implicit(read:pets, write:pets)");

    // Documentation isn't extracted, so it can't make a change.
    assert!(!base.to_string().contains("Adopt a pet"));

    let comparison = projections_comparator_default::compare(&base, &head, &json!({})).unwrap();
    // A changed parameter (and an added one) is a modified operation.
    assert_eq!(status(&comparison, "operation:listPets"), "modified");
    assert_eq!(
        signature(&head, "operation:listPets"),
        "listPets(query limit?: integer($int32, minimum: 1, maximum: 50) = 20, query status?: Status) → 200: Pet[], default: Error"
    );
    assert_eq!(status(&comparison, "operation:updatePet"), "removed");
    assert_eq!(status(&comparison, "operation:deletePet"), "added");
    assert_eq!(
        entity(&head, "operation:deletePet")["data"]["security"],
        json!(["petstore_auth(write:pets)", "api_key"])
    );
    assert_eq!(status(&comparison, "schema:Pet status"), "added");
    assert_eq!(signature(&head, "schema:Pet status"), "status?: Status");
    assert_eq!(status(&comparison, "schema:Dog bark"), "modified");
    assert_eq!(status(&comparison, "schema:Error code"), "modified");
    assert_eq!(status(&comparison, "security:api_key"), "added");
    // A change to a referenced schema shows on it, not on the operations that use it.
    assert_eq!(status(&comparison, "operation:showPetById"), "unchanged");
    assert_eq!(status(&comparison, "schema:Pet"), "unchanged");
}

#[test]
fn a_swagger_2_document_reads_as_openapi_does() {
    let swagger = extract("swagger", "swagger.json");
    assert_eq!(swagger["metadata"]["specification"], "Swagger");
    assert_eq!(swagger["metadata"]["specificationVersion"], "2.0");
    // Type and constraints stated on the parameter itself; collectionFormat kept.
    assert_eq!(
        signature(&swagger, "operation:Items_List"),
        "Items_List(query page?: integer(minimum: 1) = 1, query tags?: string[](collectionFormat: csv)) → 200: Item[]"
    );
    // The body parameter is the body; a shared path parameter reads through its $ref.
    assert_eq!(
        signature(&swagger, "operation:Items_Create"),
        "Items_Create(body: Item) → 201: Item, 400: Problem"
    );
    assert_eq!(
        entity(&swagger, "operation:Items_Create")["data"]["security"],
        json!(["oauth(inventory:write)"])
    );
    assert_eq!(entity(&swagger, "operation:Items_List")["data"]["security"], json!(["basic"]));
    // An operation's produces overrides the document's; a shared response reads through its $ref.
    assert_eq!(
        signature(&swagger, "operation:Items_Get"),
        "Items_Get(path itemId: string(pattern: ^[A-Z]{3}-[0-9]+$)) → 200: Item (application/json, application/xml), 404: Problem (application/json, application/xml)"
    );
    assert_eq!(
        signature(&swagger, "operation:Items_Delete"),
        "deprecated Items_Delete(path itemId: string(pattern: ^[A-Z]{3}-[0-9]+$)) → 204"
    );
    // Form fields are one multipart body.
    assert_eq!(
        signature(&swagger, "operation:Items_SetImage"),
        "Items_SetImage(path itemId: string(pattern: ^[A-Z]{3}-[0-9]+$), body: { alt?: string, image: file } (multipart/form-data)) → 204"
    );
    // definitions are schemas, as components.schemas are.
    assert_eq!(signature(&swagger, "schema:Item location"), "location?: Location");
    assert_eq!(
        signature(&swagger, "schema:Item attributes"),
        "attributes?: {[key: string]: string}"
    );
    assert_eq!(signature(&swagger, "schema:Item discontinued"), "discontinued?: boolean | null");
    assert_eq!(signature(&swagger, "schema:Perishable"), "object extends Item");
    assert_eq!(signature(&swagger, "schema:Perishable expires"), "expires: string($date)");
    assert_eq!(signature(&swagger, "security:basic"), "basic");
    assert_eq!(
        signature(&swagger, "security:oauth"),
        "oauth2 accessCode(inventory:read, inventory:write)"
    );
}

#[test]
fn a_missing_document_is_absent_and_an_unknown_one_fails() {
    let missing = extract("swagger", "openapi.yaml");
    assert_eq!(missing["presence"], "absent");
    assert_eq!(missing["missingInputs"], json!(["openapi.yaml"]));
    assert!(missing["entities"].as_array().unwrap().is_empty());

    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("package.json"), "{\"name\": \"pkg\"}").unwrap();
    std::fs::write(directory.path().join("future.yaml"), "openapi: 4.0.0\n").unwrap();
    let files = vec!["future.yaml".to_owned(), "package.json".to_owned()];
    for (document, error) in [
        ("package.json", "has no top-level `openapi` or `swagger` version"),
        ("future.yaml", "reads OpenAPI 3.x and Swagger 2.0"),
    ] {
        let definition = json!({"id": "api", "extractor": "openapi-spec", "inputs": {"document": document}});
        let context = Process::new(directory.path())
            .context(directory.path(), definition)
            .with_files(files.clone());
        let failure = format!("{:#}", collect(&context).unwrap_err());
        assert!(failure.contains(error), "{failure}");
    }
}

#[test]
fn operations_sharing_an_operation_id_are_told_apart_by_method_and_path() {
    let root = json!({
        "openapi": "3.1.0",
        "paths": {
            "/a": {"get": {"operationId": "get", "responses": {}}},
            "/b": {"get": {"operationId": "get", "responses": {}}},
            "/c": {"$ref": "#/components/pathItems/c"},
            "/d": {"delete": {"deprecated": true, "responses": {"204": {"description": "Gone."}}}},
        },
        "webhooks": {"newPet": {"post": {"requestBody": {"content": {"application/json": {"schema": {"$ref": "#/components/schemas/Pet"}}}}}}},
        "components": {
            "pathItems": {"c": {"get": {"operationId": "getC"}}},
            "schemas": {
                "Pet": {"type": "string"},
                "Owner": {"type": ["object", "null"], "properties": {"name": {"type": "string"}}},
            },
        },
    });
    let (extraction, notes) = projections_extractor_openapi_spec::extract(&root, "openapi.json").unwrap();
    let ids: Vec<&str> = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "operation:GET /a",
            "operation:GET /b",
            "operation:getC",
            "operation:DELETE /d",
            "webhook:newPet POST",
            "schema:Owner",
            "schema:Owner name",
            "schema:Pet"
        ]
    );
    // Without a name, `deprecated` stays a modifier apart from the parameters: `deprecated(…)` would read as a call.
    assert_eq!(signature(&extraction, "operation:DELETE /d"), "deprecated () → 204");
    // OpenAPI 3.1 nullability, a `type` array with "null", on an object with properties.
    assert_eq!(signature(&extraction, "schema:Owner"), "object | null");
    assert_eq!(signature(&extraction, "webhook:newPet POST"), "(body?: Pet)");
    assert_eq!(entity(&extraction, "webhook:newPet POST")["label"], "POST newPet (webhook)");
    assert_eq!(
        notes,
        ["operationId get is used by 2 operations; they are identified by method and path instead"]
    );
}
