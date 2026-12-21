//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's schema conventions composed on top
//! of the built-in's default composition, through the public library alone, without changing the built-in. Its stages
//! are the example the README's "Extending" section shows.

use projections_extractor_graphql::{Options, Pipeline, STAGE_DIRECTIVES, STAGE_TYPES, Source, Stage, defaults, extract, member_id};
use serde_json::{Map, Value, json};

/// A schema with an internal field and type, and an owner in a type's description.
fn sources() -> Vec<Source> {
    let schema = r#"
        directive @internal on FIELD_DEFINITION | OBJECT

        type Query {
          me: User
          debugCache: CacheStats @internal
        }

        """
        A person who signs in.
        Owner: identity
        """
        type User {
          id: ID!
          name: String
        }

        type CacheStats @internal {
          hits: Int!
        }
    "#;
    vec![Source {
        file: "schema.graphql".into(),
        text: schema.into(),
    }]
}

/// The team's conventions: a field or type marked `@internal` isn't part of the published schema, and the team that
/// owns a type, named on an `Owner:` line of its description, is an attribute of it, so a change of owner shows.
fn conventions() -> Stage {
    Stage::new("conventions", |api| {
        let internal: Vec<String> = api
            .declarations
            .iter()
            .filter(|declaration| declaration.directive("internal").is_some())
            .map(|declaration| declaration.id().to_owned())
            .collect();
        for id in internal {
            api.remove(&id);
        }
        for declaration in &mut api.declarations {
            let owner = declaration
                .description
                .as_deref()
                .and_then(|description| description.lines().find_map(|line| line.strip_prefix("Owner: ")))
                .map(str::to_owned);
            if let Some(owner) = owner {
                declaration.attribute("owner", &owner);
            }
        }
        Ok(())
    })
}

/// The conventions on top of the built-in.
fn compose() -> Pipeline {
    defaults(&Options::default()).after(STAGE_DIRECTIVES, [conventions()])
}

/// The extraction `pipeline` make of the schema: its entities by ID, and its relationships as `from -> to`.
fn extraction(pipeline: Pipeline) -> (Map<String, Value>, Vec<String>) {
    let (extraction, _) = extract(&sources(), pipeline).unwrap();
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
fn a_teams_schema_conventions_compose_on_the_default() {
    let (built_in, built_in_relationships) = extraction(defaults(&Options::default()));
    let (extended, relationships) = extraction(compose());

    // The internal field and type are gone, the type's fields and the relationships to them too.
    let internal = ["type:Query.debugCache", "type:CacheStats", "type:CacheStats.hits"];
    for id in internal {
        assert!(built_in.contains_key(id) && !extended.contains_key(id), "{id}");
    }
    assert!(built_in_relationships.contains(&"type:CacheStats -> type:CacheStats.hits".to_owned()));
    assert!(
        !relationships
            .iter()
            .any(|edge| edge.contains("CacheStats") || edge.contains("debugCache"))
    );

    // The owner is an attribute.
    assert_eq!(
        extended["type:User"]["data"]["attributes"],
        json!([{"name": "owner", "value": "identity"}])
    );

    // Everything else the built-in reads is there, as the built-in reads it.
    for (id, entity) in built_in.iter().filter(|(id, _)| !internal.contains(&id.as_str())) {
        let mut found = extended[id].clone();
        if id == "type:User" {
            found["data"].as_object_mut().unwrap().remove("attributes");
        }
        assert_eq!(&found, entity, "{id}");
    }
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let error = extract(&sources(), defaults(&Options::default()).before("fields", [conventions()]))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a stage before `fields`")
            && error.contains("graphql-schema/schema, graphql-schema/types, graphql-schema/directives"),
        "{error}"
    );
}

#[test]
fn an_extension_writes_its_own_declarations_as_the_built_in_does() {
    // Each root query field is an operation of the team's own, its signature as the built-in writes the field.
    let operations = Stage::new("operations", |api| {
        let query = api.schema.types["Query"].clone();
        for field in &query.fields {
            let read = projections_extractor_graphql::field("Query", field);
            let signature = read.entity["data"]["signature"].clone();
            api.declarations.push(projections_extractor_graphql::Declaration::new(json!({
                "id": format!("operation:{}", field.name), "kind": "operation", "label": field.name,
                "data": {"signature": signature},
            })));
        }
        Ok(())
    });
    let (extended, _) = extraction(defaults(&Options::default()).after(STAGE_TYPES, [operations]));
    assert_eq!(extended["operation:me"]["data"]["signature"], "me: User");
    assert_eq!(
        extended[&member_id("Query", "me")]["data"]["signature"],
        extended["operation:me"]["data"]["signature"]
    );
}
