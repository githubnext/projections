//! The extension conformance test (docs/design/decomposable-built-ins.md): a team's conventions composed on top of the
//! built-in's default composition, through the public library alone, without changing the built-in. Its passes are
//! the example the README's "Extending" section shows.
//!
//! The facts are the helper's of an invented company's shipping model, `efcore-schema/tests/fixtures/wrenfield`, as
//! `efcore-schema/tests/output.rs` pins them, so this test needs no .NET.

use projections_extractor_efcore::{
    Facts, PASS_INDEXES, PASS_KEYS, PASS_RELATIONS, PASS_TABLES, Pass, Passes, build, column_id, defaults, edge_id, table_id,
};
use serde_json::{Value, json};
use std::path::Path;

/// Wrenfield's value converter: a `Money` stored as its minor units.
const MONEY: &str = "Wrenfield:Wrenfield.Platform.MoneyConverter";
/// Wrenfield's marker for a column of personal data, with its category.
const PERSONAL_DATA: &str = "Wrenfield:Wrenfield.Platform.PersonalDataAttribute";
/// Wrenfield's marker for an entity of one tenant, whose shadow `TenantId` its conventions add.
const TENANT_SCOPED: &str = "Wrenfield:Wrenfield.Platform.ITenantScoped";
/// The attribute naming the team that owns a table, or a column of another team's.
const OWNED_BY: &str = "Wrenfield:Wrenfield.Platform.OwnedByAttribute";
/// Wrenfield's marker for an entity that is never deleted, only flagged and hidden by a query filter.
const SOFT_DELETED: &str = "Wrenfield:Wrenfield.Platform.ISoftDeleted";
/// The annotation marking an entity or property whose changes the audit log records.
const AUDITED: &str = "Wrenfield:Audited";

/// Marks each money column with what it stores, each column of personal data with its category, each column of
/// another team's with its owner, and each audited column.
fn columns() -> Pass {
    Pass::new("columns", |schema| {
        for table in &schema.facts.tables {
            for column in &table.columns {
                let Some(entity) = schema.graph.entity(&column_id(&table.id(), &column.name)) else {
                    continue;
                };
                for mapping in &column.mappings {
                    if mapping.converter.as_deref() == Some(MONEY) {
                        entity["data"]["money"] = json!({"storedAs": mapping.provider_clr_type});
                    }
                    if let Some(personal) = mapping.attribute(PERSONAL_DATA) {
                        entity["data"]["personalData"] = personal.arguments.first().cloned().unwrap_or(Value::Null);
                    }
                    if let Some(owner) = mapping.attribute(OWNED_BY) {
                        entity["data"]["owner"] = owner.arguments.first().cloned().unwrap_or(Value::Null);
                    }
                    if mapping.has_annotation(AUDITED) {
                        entity["data"]["audited"] = json!(true);
                    }
                }
            }
        }
        Ok(())
    })
}

/// Marks each table with its owner, whether it is audited, the column that scopes it to a tenant, and whether a query
/// filter hides its deleted rows.
fn tables() -> Pass {
    Pass::new("tables", |schema| {
        for table in &schema.facts.tables {
            let types: Vec<_> = (table.entity_types.iter())
                .filter_map(|name| schema.facts.entity_type(name))
                .filter(|entity_type| !entity_type.owned)
                .collect();
            let Some(entity) = schema.graph.entity(&table.id()) else {
                continue;
            };
            if let Some(owner) = types.iter().find_map(|entity_type| entity_type.attribute(OWNED_BY)) {
                entity["data"]["owner"] = owner.arguments.first().cloned().unwrap_or(Value::Null);
            }
            if types.iter().any(|entity_type| entity_type.has_annotation(AUDITED)) {
                entity["data"]["audited"] = json!(true);
            }
            let tenant = (table.columns.iter()).find(|column| {
                column
                    .mappings
                    .iter()
                    .any(|mapping| mapping.shadow && mapping.property == "TenantId")
            });
            if let Some(tenant) = tenant.filter(|_| types.iter().any(|entity_type| entity_type.implements(TENANT_SCOPED))) {
                entity["data"]["tenantColumn"] = json!(tenant.name);
            }
            if types
                .iter()
                .any(|entity_type| entity_type.query_filter && entity_type.implements(SOFT_DELETED))
            {
                entity["data"]["softDelete"] = json!(true);
            }
        }
        Ok(())
    })
}

/// Draws each owned type mapped into its owner's table as a component of that table, linked to its columns.
fn components() -> Pass {
    Pass::new("components", |schema| {
        for table in &schema.facts.tables {
            let table_id = table.id();
            for name in &table.entity_types {
                let Some(owned) = schema.facts.entity_type(name).filter(|entity_type| entity_type.owned) else {
                    continue;
                };
                let navigation = owned
                    .ownership
                    .as_ref()
                    .and_then(|ownership| ownership.navigation.clone())
                    .unwrap_or_default();
                let id = format!("wrenfield-component:{table_id}:{navigation}");
                schema
                    .graph
                    .add_entity(&id, "component", &navigation, json!({"type": owned.clr_type}))?;
                schema.graph.link("component", &table_id, &id);
                let columns = (table.columns.iter()).filter(|column| {
                    column
                        .mappings
                        .iter()
                        .any(|mapping| &mapping.entity_type == name && !mapping.shadow)
                });
                for column in columns {
                    schema.graph.link("component-column", &id, &column_id(&table_id, &column.name));
                }
            }
        }
        Ok(())
    })
}

fn facts() -> Facts {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/wrenfield.facts.json");
    Facts::from_value(serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()).unwrap()
}

/// Wrenfield's conventions on top of the built-in.
fn wrenfield() -> Passes {
    defaults().after(PASS_TABLES, [columns(), tables(), components()])
}

fn entity<'a>(extraction: &'a Value, id: &str) -> &'a Value {
    (extraction["entities"].as_array().unwrap().iter())
        .find(|entity| entity["id"] == id)
        .unwrap_or_else(|| panic!("no {id}"))
}

/// `extraction` without what Wrenfield's passes add to it.
fn without_conventions(mut extraction: Value) -> Value {
    let entities = extraction["entities"].as_array_mut().unwrap();
    entities.retain(|entity| entity["kind"] != "component");
    for entity in entities {
        if let Some(data) = entity["data"].as_object_mut() {
            for key in ["money", "personalData", "owner", "audited", "tenantColumn", "softDelete"] {
                data.remove(key);
            }
        }
    }
    let relationships = extraction["relationships"].as_array_mut().unwrap();
    relationships.retain(|relationship| !relationship["kind"].as_str().unwrap().starts_with("component"));
    extraction
}

#[test]
fn a_team_composes_its_conventions_on_the_built_in() {
    let built_in = build(facts(), &defaults()).unwrap();
    let extended = build(facts(), &wrenfield()).unwrap();
    let (customers, shipments) = (table_id(None, "customers"), table_id(None, "shipments"));

    // A value converter, a CLR attribute on an owned type's property and a property's annotation.
    assert_eq!(
        entity(&extended, &column_id(&customers, "CreditLimit"))["data"]["money"],
        json!({"storedAs": "System.Private.CoreLib:System.Int64"})
    );
    assert_eq!(
        entity(&extended, &column_id(&customers, "Email"))["data"]["personalData"],
        "contact"
    );
    assert_eq!(
        entity(&extended, &column_id(&shipments, "Destination_Postcode"))["data"]["personalData"],
        "location"
    );
    assert_eq!(entity(&extended, &column_id(&shipments, "Charge"))["data"]["owner"], "billing");
    assert_eq!(entity(&extended, &column_id(&shipments, "Charge"))["data"]["audited"], true);
    assert!(
        entity(&extended, &column_id(&shipments, "Reference"))["data"]
            .get("audited")
            .is_none()
    );
    assert!(
        entity(&extended, &column_id(&shipments, "Reference"))["data"]
            .get("money")
            .is_none()
    );

    // An entity type's annotation, a shadow tenant key and a query filter.
    let customers_table = &entity(&extended, &customers)["data"];
    assert_eq!(customers_table["owner"], "accounts");
    assert_eq!(customers_table["audited"], true);
    assert_eq!(customers_table["tenantColumn"], "tenant_id");
    assert!(customers_table.get("softDelete").is_none());
    let shipments_table = &entity(&extended, &shipments)["data"];
    assert_eq!(shipments_table["owner"], "operations");
    assert_eq!(shipments_table["tenantColumn"], "tenant_id");
    assert_eq!(shipments_table["softDelete"], true);
    assert!(shipments_table.get("audited").is_none());

    // Owned types, each a component of its owner's table with its own columns, not the key it shares.
    let destination = format!("wrenfield-component:{shipments}:Destination");
    assert_eq!(
        entity(&extended, &destination)["data"]["type"],
        "Wrenfield:Wrenfield.Shipping.Address"
    );
    let linked: Vec<&str> = (extended["relationships"].as_array().unwrap().iter())
        .filter(|relationship| relationship["kind"] == "component-column" && relationship["from"] == destination)
        .map(|relationship| relationship["to"].as_str().unwrap())
        .collect();
    assert_eq!(
        linked,
        ["Destination_City", "Destination_Postcode", "Destination_Street"].map(|column| column_id(&shipments, column))
    );
    assert!(
        (extended["relationships"].as_array().unwrap().iter())
            .any(|relationship| relationship["id"] == edge_id("component", &shipments, &destination))
    );

    // Every item the built-in draws is there, unchanged, under the same ID.
    assert_eq!(without_conventions(extended), built_in);
}

#[test]
fn passes_are_replaced_and_left_out_by_name() {
    // Without keys and indexes, none is drawn; tables, columns and foreign keys are.
    let bare = build(facts(), &defaults().without(PASS_KEYS).without(PASS_INDEXES)).unwrap();
    let kinds: Vec<&Value> = bare["entities"].as_array().unwrap().iter().map(|entity| &entity["kind"]).collect();
    assert!(!kinds.contains(&&json!("primary-key")) && !kinds.contains(&&json!("index")));
    assert!(kinds.contains(&&json!("column")));
    assert!(
        bare["relationships"]
            .as_array()
            .unwrap()
            .iter()
            .any(|relationship| relationship["kind"] == "relation")
    );

    // A team that keeps its foreign keys out of the diagram replaces the pass that draws them.
    let keyless = build(facts(), &defaults().replace(PASS_RELATIONS, Pass::new("no-relations", |_| Ok(())))).unwrap();
    assert!(
        !keyless["relationships"]
            .as_array()
            .unwrap()
            .iter()
            .any(|relationship| relationship["kind"] == "relation")
    );

    let error = build(facts(), &defaults().after("views", [tables()])).unwrap_err();
    assert_eq!(
        format!("{error:#}"),
        "the composition was to run a pass after `views`, which it doesn't have; its passes are tables, keys, indexes, checks, relations, limitations"
    );
}
