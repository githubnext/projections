//! The extension conformance test: Fernhollow's house conventions, composed on top of the built-in through the library
//! alone, without changing what the built-in draws.
//!
//! Fernhollow (an invented company) registers its services by two conventions of its own. `AddFernhollowHandlers`
//! scans an assembly for message handlers, the way Scrutor does, and each handler declares the module it belongs to with
//! `[Module("Billing")]`. `AddFernhollowClient<T>()` registers a typed client through a factory, which the container
//! can't see into, though the team knows it creates each client over the shared `IChannel`. The facts are those the
//! helper reads from `fixtures/fernhollow` (pinned by dotnet-di's native output test).

use projections_extractor_dotnet_services::{
    Binding, Collection, DEPENDS_ON, Facts, IMPLEMENTATION, IMPLEMENTS, Pipeline, Registration, STAGE_DEPENDENCIES, STAGE_LIMITATIONS,
    STAGE_REGISTRATIONS, Stage, build, defaults, implementation_id, service_id,
};
use serde_json::{Value, json};
use std::path::Path;

const MODULE_ATTRIBUTE: &str = "Fernhollow:Fernhollow.Platform.ModuleAttribute";
const CLIENT_FACTORY: &str = "Fernhollow:Fernhollow.Platform.FernhollowServiceCollectionExtensions::AddFernhollowClient<";
const CHANNEL: &str = "Fernhollow:Fernhollow.Platform.IChannel";
const CLOCK: &str = "Fernhollow:Fernhollow.Platform.IClock";
const PARCEL_HANDLER: &str = "Fernhollow:Fernhollow.Shipping.ParcelHandler";

fn facts() -> Facts {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fernhollow.facts.json");
    Facts::from_value(serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()).unwrap()
}

/// Each module a handler declares (`[Module("Billing")]`) is a `module` that provides the handler's registrations.
fn modules() -> Stage {
    Stage::new("fernhollow-modules", |collection| {
        let mut provided = vec![];
        for registered in &collection.registered {
            let Some(Binding::Type(implementation)) = registered.registration.binding() else {
                continue;
            };
            let declared = collection
                .facts
                .type_facts(implementation)
                .and_then(|facts| facts.attribute(MODULE_ATTRIBUTE));
            if let Some(name) = declared.and_then(|attribute| attribute.arguments.first()).and_then(Value::as_str) {
                provided.push((name.to_owned(), registered.id.clone()));
            }
        }
        for (name, registration) in provided {
            let module = format!("fernhollow-module:{name}");
            collection.add_entity(&module, "module", &name, json!({}));
            collection.link("provides", &module, &registration, json!({}));
            if let Some(entity) = collection.entity(&registration) {
                entity["data"]["module"] = json!(name);
            }
        }
        Ok(())
    })
}

/// Each typed client's factory is an implementation that depends on the shared channel it creates the client over.
fn clients() -> Stage {
    Stage::new("fernhollow-clients", |collection| {
        let factories: Vec<(String, String)> = collection
            .registered
            .iter()
            .filter_map(|registered| match registered.registration.binding()? {
                Binding::Factory(factory) if factory.binds.starts_with(CLIENT_FACTORY) => {
                    Some((registered.id.clone(), factory.shown.clone()))
                }
                _ => None,
            })
            .collect();
        let channel = service_id(CHANNEL, "unkeyed");
        for (registration, shown) in factories {
            let factory = format!("fernhollow-client:{registration}");
            collection.add_entity(&factory, IMPLEMENTATION, &shown, json!({"factory": shown}));
            collection.link(IMPLEMENTS, &registration, &factory, json!({}));
            let data = json!({"parameter": "channel", "injection": "factory", "collection": false, "optional": false});
            collection.derive(DEPENDS_ON, &factory, &channel, "channel", data);
        }
        Ok(())
    })
}

/// The host's own service provider supplies the clock, which the collection doesn't hold.
fn clock() -> Stage {
    Stage::new("fernhollow-clock", |collection| {
        collection.register(Registration::of_type(
            CLOCK,
            "Singleton",
            "Fernhollow:Fernhollow.Platform.SystemClock",
        ))?;
        Ok(())
    })
}

fn ids(extraction: &Value, field: &str) -> Vec<String> {
    extraction[field]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap().to_owned())
        .collect()
}

fn item<'a>(extraction: &'a Value, field: &str, id: &str) -> &'a Value {
    extraction[field].as_array().unwrap().iter().find(|item| item["id"] == id).unwrap()
}

#[test]
fn conventions_compose_on_top_of_the_built_in_without_changing_it() {
    let built_in = build(facts(), json!({}), &defaults()).unwrap();
    let conventions = defaults().after(STAGE_DEPENDENCIES, [modules(), clients()]);
    let extended = build(facts(), json!({}), &conventions).unwrap();

    // Every item the built-in draws is there, unchanged, but the module the convention names on each handler's
    // registration.
    for field in ["entities", "relationships"] {
        for id in ids(&built_in, field) {
            let mut extended = item(&extended, field, &id).clone();
            if let Some(data) = extended["data"].as_object_mut() {
                data.remove("module");
            }
            assert_eq!(&extended, item(&built_in, field, &id), "{id}");
        }
    }
    assert_eq!(extended["metadata"], built_in["metadata"]);

    // The modules the handlers declare, each providing its handler's registration.
    let invoice = "service:Fernhollow:Fernhollow.Platform.IMessageHandler`1[Fernhollow:Fernhollow.Billing.InvoiceIssued]:unkeyed:registration:Fernhollow:Fernhollow.Billing.InvoiceHandler";
    assert_eq!(item(&extended, "entities", "fernhollow-module:Billing")["kind"], "module");
    assert_eq!(item(&extended, "entities", invoice)["data"]["module"], "Billing");
    let provides: Vec<(&str, &str)> = extended["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|relationship| relationship["kind"] == "provides")
        .map(|relationship| (relationship["from"].as_str().unwrap(), relationship["to"].as_str().unwrap()))
        .collect();
    assert_eq!(provides.len(), 2, "{provides:?}");
    assert!(provides.contains(&("fernhollow-module:Billing", invoice)), "{provides:?}");

    // The typed client's factory depends on the channel, which the built-in can't tell.
    let client = "service:Fernhollow:Fernhollow.Shipping.LedgerClient:unkeyed:registration:factory:Fernhollow:Fernhollow.Platform.FernhollowServiceCollectionExtensions::AddFernhollowClient<Fernhollow:Fernhollow.Shipping.LedgerClient>:lambda";
    let factory = format!("fernhollow-client:{client}");
    assert_eq!(
        item(&extended, "entities", &factory)["data"]["factory"],
        "lambda in FernhollowServiceCollectionExtensions.AddFernhollowClient<LedgerClient>"
    );
    let depends: Vec<&Value> = extended["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|relationship| relationship["kind"] == DEPENDS_ON && relationship["from"] == factory.as_str())
        .collect();
    assert_eq!(depends.len(), 1);
    assert_eq!(depends[0]["to"], service_id(CHANNEL, "unkeyed"));
    assert_eq!(depends[0]["confidence"], "derived");
    assert!(
        !ids(&built_in, "relationships")
            .iter()
            .any(|id| id.starts_with("edge:dependsOn:") && id.contains(&factory)),
        "the built-in draws no dependency of a factory"
    );
}

#[test]
fn a_registration_a_convention_adds_serves_the_containers_constructor_selection() {
    let parcel = implementation_id(PARCEL_HANDLER);
    let parameters = |extraction: &Value| -> Vec<String> {
        extraction["relationships"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|relationship| relationship["kind"] == DEPENDS_ON && relationship["from"] == parcel.as_str())
            .map(|relationship| relationship["data"]["parameter"].as_str().unwrap().to_owned())
            .collect()
    };
    let built_in = build(facts(), json!({}), &defaults()).unwrap();
    assert_eq!(parameters(&built_in), ["channel"]);
    // Registered before the dependencies are drawn, the clock makes the greedier constructor the one the container
    // calls.
    let with_clock = build(facts(), json!({}), &defaults().before(STAGE_DEPENDENCIES, [clock()])).unwrap();
    assert_eq!(parameters(&with_clock), ["channel", "clock"]);
    // After them, it is drawn, but the dependencies already are.
    let after = build(facts(), json!({}), &defaults().after(STAGE_DEPENDENCIES, [clock()])).unwrap();
    assert_eq!(parameters(&after), ["channel"]);
    assert!(ids(&after, "entities").contains(&service_id(CLOCK, "unkeyed")));
}

#[test]
fn passes_are_replaced_and_left_out_by_name() {
    let without = build(facts(), json!({}), &defaults().without(STAGE_LIMITATIONS)).unwrap();
    assert!(without["metadata"].get("limitations").is_none());
    // Only the handlers' registrations, by a registrations stage of the team's own.
    let handlers_only = Stage::new(STAGE_REGISTRATIONS, |collection: &mut Collection| {
        for registration in collection.facts.registrations.clone() {
            if registration.service.contains("IMessageHandler`1[") {
                collection.register(registration)?;
            }
        }
        Ok(())
    });
    let replaced = build(facts(), json!({}), &defaults().replace(STAGE_REGISTRATIONS, handlers_only)).unwrap();
    let services: Vec<&Value> = replaced["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| entity["kind"] == "service")
        .collect();
    assert_eq!(services.len(), 2, "{services:?}");
    // A stage's own inputs come from the definition.
    let read = Stage::new("inputs", |collection: &mut Collection| {
        anyhow::ensure!(collection.inputs["moduleAttribute"] == MODULE_ATTRIBUTE, "unexpected inputs");
        Ok(())
    });
    let pipeline: Pipeline = defaults().after(STAGE_LIMITATIONS, [read]);
    build(facts(), json!({"moduleAttribute": MODULE_ATTRIBUTE}), &pipeline).unwrap();
}
