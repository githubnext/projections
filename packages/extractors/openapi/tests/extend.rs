//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's API conventions composed on top of
//! the built-in's default composition, through the public library alone, without changing the built-in. Its stages are
//! the example the README's "Extending" section shows.

use projections_extractor_openapi::{
    Options, Pipeline, STAGE_EXTENSIONS, STAGE_SECURITY, Stage, collect, defaults, extensions, extract_with, schema_id, type_of,
};
use projections_extractor_sdk::testing;
use serde_json::{Map, Value, json};
use std::path::Path;

/// An API with an internal operation, whose own parameter and inline response properties are members of it, and an
/// audience on an operation and a schema.
fn document() -> String {
    json!({
        "openapi": "3.0.3",
        "info": {"title": "Pets", "version": "1"},
        "paths": {
            "/pets": {"get": {"operationId": "listPets", "x-audience": "partners", "responses": {"200": {"description": "ok",
                "content": {"application/json": {"schema": {"type": "array", "items": {"$ref": "#/components/schemas/Pet"}}}}}}}},
            "/admin/reindex": {"post": {"operationId": "reindex", "x-internal": true,
                "parameters": [{"name": "force", "in": "query", "schema": {"type": "boolean"}}],
                "responses": {"200": {"description": "ok", "content": {"application/json": {"schema": {"type": "object",
                    "properties": {"queued": {"type": "integer"}}}}}}}}},
        },
        "components": {"schemas": {"Pet": {"type": "object", "x-audience": "public", "properties": {"name": {"type": "string", "format": "name"}}}}},
    })
    .to_string()
}

/// The team's conventions: an operation marked `x-internal: true` isn't part of the published API, and a
/// declaration's `x-audience` is an attribute, so a change to who may use it shows.
fn conventions() -> Stage {
    Stage::new("conventions", |api| {
        let internal: Vec<String> = api
            .declarations
            .iter()
            .filter(|declaration| declaration.object.is_some_and(|object| object["x-internal"] == true))
            .map(|declaration| declaration.id().to_owned())
            .collect();
        for id in internal {
            api.remove(&id);
        }
        for declaration in &mut api.declarations {
            if let Some(audience) = declaration.object.and_then(|object| object["x-audience"].as_str()) {
                declaration.attribute("audience", audience);
            }
        }
        Ok(())
    })
}

/// The conventions on top of the built-in.
fn compose() -> Pipeline {
    defaults(&Options::default()).after(STAGE_SECURITY, [conventions()])
}

/// The extraction `pipeline` make of the document: its entities by ID, and its relationships as `from -> to`.
fn extraction(pipeline: Pipeline) -> (Map<String, Value>, Vec<String>) {
    let (extraction, _) = extract_with("openapi.json", &document(), pipeline).unwrap();
    let entities = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entity| (entity["id"].as_str().unwrap().to_owned(), entity.clone()))
        .collect();
    let relationships = extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .map(|relationship| {
            format!(
                "{} -> {}",
                relationship["from"].as_str().unwrap(),
                relationship["to"].as_str().unwrap()
            )
        })
        .collect();
    (entities, relationships)
}

#[test]
fn a_teams_api_conventions_compose_on_the_default() {
    let (built_in, built_in_relationships) = extraction(defaults(&Options::default()));
    let (extended, relationships) = extraction(compose());

    // The internal operation and its members are gone, with the relationships to them.
    assert!(built_in.contains_key("operation:reindex") && built_in.contains_key("operation:reindex query force"));
    assert!(
        !extended.keys().any(|id| id.starts_with("operation:reindex")),
        "{:?}",
        extended.keys()
    );
    assert!(
        !relationships.iter().any(|id| id.contains("operation:reindex")),
        "{relationships:?}"
    );
    assert!(built_in_relationships.iter().any(|id| id.contains("operation:reindex")));

    // The audience is an attribute, before the quiet details the built-in writes.
    assert_eq!(
        extended["operation:listPets"]["data"]["attributes"],
        json!([{"name": "audience", "value": "partners"}])
    );
    assert_eq!(
        extended["schema:Pet"]["data"]["attributes"],
        json!([{"name": "audience", "value": "public"}])
    );

    // Everything else the built-in reads is there, as the built-in reads it.
    for (id, entity) in built_in.iter().filter(|(id, _)| !id.starts_with("operation:reindex")) {
        let mut entity = entity.clone();
        if let Some(object) = entity["data"].as_object_mut()
            && ["operation:listPets", "schema:Pet"].contains(&id.as_str())
        {
            object.remove("attributes");
        }
        let mut found = extended[id].clone();
        if let Some(object) = found["data"].as_object_mut()
            && ["operation:listPets", "schema:Pet"].contains(&id.as_str())
        {
            object.remove("attributes");
        }
        assert_eq!(found, entity, "{id}");
    }
}

#[test]
fn an_attribute_goes_before_the_quiet_details() {
    let audience = Stage::new("audience", |api| {
        if let Some(declaration) = api.declaration("schema:Pet name") {
            declaration.attribute("audience", "public");
        }
        Ok(())
    });
    let (extended, _) = extraction(defaults(&Options::default()).after(STAGE_SECURITY, [audience]));
    assert_eq!(
        extended["schema:Pet name"]["data"]["attributes"],
        json!([{"name": "audience", "value": "public"}, {"name": "format", "value": "name", "quiet": true}])
    );
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let error = extract_with(
        "openapi.json",
        &document(),
        defaults(&Options::default()).before("paths", [conventions()]),
    )
    .unwrap_err()
    .to_string();
    assert!(
        error.contains("a stage before `paths`")
            && error.contains(
                "openapi-spec/extensions, openapi-spec/operations, openapi-spec/shared, openapi-spec/schemas, openapi-spec/security"
            ),
        "{error}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let error = extract_with(
        "openapi.json",
        &document(),
        defaults(&Options::default())
            .before(
                "openapi-spec/extensions",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .before("paths", [conventions()]),
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("a stage before `paths`, which it doesn't have"), "{error}");
}

#[test]
fn the_first_missing_stage_is_reported_and_cannot_be_left_out() {
    let composition = || {
        defaults(&Options::default())
            .replace("nope", Stage::new("mine", |_| Ok(())))
            .without("missing nope")
            .before("also-nope", vec![])
    };
    let checked = format!("{:#}", composition().check().unwrap_err());
    let error = extract_with("openapi.json", &document(), composition()).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}

#[test]
fn an_extension_writes_its_own_declarations_as_the_built_in_does() {
    // Each audience a declaration names is a declaration of its own, listing the schemas it may use.
    let audiences = Stage::new("audiences", |api| {
        let pet = api.document.root["components"]["schemas"]["Pet"].clone();
        let signature = format!("{}: {}", schema_id("Pet"), type_of(&api.document, &pet, 1));
        api.declarations.push(projections_extractor_openapi::Declaration::new(
            json!({"id": "audience:public", "kind": "audience", "label": "public", "data": {"signature": signature}}),
        ));
        Ok(())
    });
    let (extended, _) = extraction(defaults(&Options::default()).after(STAGE_SECURITY, [audiences]));
    assert_eq!(extended["audience:public"]["data"]["signature"], "schema:Pet: { name?: string }");
}

#[test]
fn a_missing_stage_fails_before_the_document_is_read_or_parsed() {
    let missing = |options: &Options| defaults(options).before("paths", [conventions()]);
    // The document isn't JSON, so parsing it fails, but the composition's failure comes first.
    let parsed = format!(
        "{:#}",
        extract_with("openapi.json", "{ not json", defaults(&Options::default())).unwrap_err()
    );
    assert!(!parsed.contains("which it doesn't have"), "{parsed}");
    let options = Options {
        document: "openapi.json".into(),
        extensions: vec![],
    };
    let error = format!("{:#}", extract_with("openapi.json", "{ not json", missing(&options)).unwrap_err());
    assert!(error.contains("a stage before `paths`, which it doesn't have"), "{error}");

    // The document is a directory, so reading it fails, but the composition's failure comes first.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let definition = json!({"id": "api", "extractor": "openapi-spec", "inputs": {"document": "src"}});
    let cx = || testing::context(root, definition.clone());
    let read = format!("{:#}", testing::extract(&cx(), |cx| collect(cx, defaults)).unwrap_err());
    assert!(!read.contains("which it doesn't have"), "{read}");
    let error = format!("{:#}", testing::extract(&cx(), |cx| collect(cx, missing)).unwrap_err());
    assert!(error.contains("a stage before `paths`, which it doesn't have"), "{error}");
}

#[test]
fn a_stage_keeps_the_options_its_factory_was_given() {
    // The built-in's options keep no extension; the team's own extensions stage, made with its own patterns, keeps one.
    let kept = defaults(&Options::default()).replace(STAGE_EXTENSIONS, extensions(vec!["x-audience".into()]));
    let (built_in, _) = extraction(defaults(&Options::default()));
    let (extended, _) = extraction(kept);
    assert!(built_in["schema:Pet"]["data"]["attributes"].is_null());
    assert_eq!(
        extended["schema:Pet"]["data"]["attributes"],
        json!([{"name": "x-audience", "value": "public"}])
    );
}
