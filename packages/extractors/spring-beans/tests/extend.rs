//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's Spring conventions composed on top
//! of the built-in's default composition, through the public library alone, without changing the built-in. Its stages
//! are the example the README's "Extending" section shows:
//!
//! - `contexts`: the team's stereotype, `@UseCase(context = "refunds")` (a `@Service`), puts a bean's service and
//!   registration in its bounded context's `module`.
//! - `remote-clients`: the company's `@Bean @RemoteClient(service = "fx-rates")` factory convention draws the other
//!   team's service the client calls, as a `remote:` entity the client's implementation `calls`.
//! - `platform`: beans of the company's platform library, `@PlatformComponent`, are the team's own too, so the
//!   extraction keeps them as it keeps the application's. It runs before `select`, which keeps the beans they inject.

use projections_extractor_sdk::{Context, testing};
use projections_extractor_spring_beans::{
    Container, Model, Options, Pipeline, STAGE_DEPENDENCIES, STAGE_REGISTRATIONS, STAGE_SELECT, Stage, compose, defaults, extract,
    implementation_id, registration_id, service_id,
};
use serde_json::{Map, Value, json};
use std::fs;
use std::path::{Path, PathBuf};

const USE_CASE: &str = "com.example.orders.house.UseCase";
const REMOTE_CLIENT: &str = "com.example.orders.house.RemoteClient";
const PLATFORM_COMPONENT: &str = "com.example.platform.PlatformComponent";

/// The prefix of the IDs the conventions add, beside the built-in's `service:` and `implementation:`.
const REMOTE_PREFIX: &str = "remote:";

/// `@UseCase(context = …)`: the bean's service and registration belong to the context's module.
fn contexts() -> Stage {
    Stage::new("contexts", |container: &mut Container| {
        let modules: Vec<(String, String)> = (container.model.beans.iter())
            .filter(|bean| container.kept.contains(&bean.name))
            .filter_map(|bean| Some((bean.name.clone(), bean.annotation(USE_CASE)?.text("context")?.to_owned())))
            .collect();
        for (name, module) in modules {
            for id in [service_id(&name), registration_id(&name)] {
                if let Some(entity) = container.entities.get_mut(&id) {
                    entity["data"]["module"] = json!(module);
                }
            }
        }
        Ok(())
    })
}

/// `@Bean @RemoteClient(service = …)`: the client's implementation calls the other team's service.
fn remote_clients() -> Stage {
    Stage::new("remote-clients", |container: &mut Container| {
        let clients: Vec<(String, String)> = (container.model.beans.iter())
            .filter(|bean| container.kept.contains(&bean.name))
            .filter_map(|bean| {
                Some((
                    bean.name.clone(),
                    bean.factory_annotation(REMOTE_CLIENT)?.text("service")?.to_owned(),
                ))
            })
            .collect();
        for (name, service) in clients {
            let remote = format!("{REMOTE_PREFIX}{service}");
            container.add_entity(json!({"id": remote, "kind": "remote-service", "label": service, "data": {"name": service}}));
            let client = implementation_id(&name);
            container.add_relationship(json!({
                "id": format!("{client}:calls:{remote}"),
                "kind": "calls",
                "from": client,
                "to": remote,
            }));
        }
        Ok(())
    })
}

/// `@PlatformComponent`: the company's platform beans are kept as the application's are, before `select` keeps the
/// beans the kept beans inject.
fn platform() -> Stage {
    Stage::new("platform", |container: &mut Container| {
        let platform: Vec<String> = (container.model.beans.iter())
            .filter(|bean| bean.annotation(PLATFORM_COMPONENT).is_some())
            .map(|bean| bean.name.clone())
            .collect();
        container.kept.extend(platform);
        Ok(())
    })
}

/// The built-in's composition, for a definition without inputs.
fn built_in() -> Pipeline {
    defaults(&Options::default())
}

/// The conventions on top of the built-in.
fn conventions(options: &Options) -> Pipeline {
    defaults(options)
        .before(STAGE_SELECT, [platform()])
        .after(STAGE_REGISTRATIONS, [contexts()])
        .after(STAGE_DEPENDENCIES, [remote_clients()])
}

/// An annotation's facts, as the helper writes them.
fn annotation(type_name: &str, distance: u32, attributes: Value) -> Value {
    json!({"type": type_name, "distance": distance, "attributes": attributes})
}

/// A component bean of class `class`, with its annotations and dependencies.
fn component(name: &str, class: &str, annotations: Vec<Value>, dependencies: Vec<Value>) -> Value {
    let label = class.rsplit('.').next().unwrap();
    json!({
        "name": name,
        "type": class,
        "registrationKind": "component",
        "implementation": {"type": class, "label": label},
        "definition": {"scope": "singleton", "role": "application"},
        "definingClass": class,
        "annotations": annotations,
        "dependencies": dependencies,
    })
}

/// A constructor dependency on the bean `target`, of type `type_name`, through the parameter `parameter`.
fn injects(parameter: &str, type_name: &str, target: &str) -> Value {
    json!({
        "point": format!("constructor:{type_name}"),
        "injection": "constructor",
        "parameter": parameter,
        "requestedType": type_name,
        "targets": [target],
        "confidence": "authoritative",
    })
}

/// The bean model of an application that follows the conventions, as the helper writes it.
fn model() -> Model {
    let service = annotation("org.springframework.stereotype.Service", 1, json!({"value": ""}));
    let use_case = annotation(USE_CASE, 0, json!({"context": "refunds", "value": ""}));
    let platform = annotation(PLATFORM_COMPONENT, 0, json!({}));
    let mut fx_rates = component("fxRates", "com.example.orders.house.FixedRates", vec![], vec![]);
    fx_rates["type"] = json!("com.example.orders.house.FxRates");
    fx_rates["registrationKind"] = json!("factory-method");
    fx_rates["definingClass"] = json!("com.example.orders.house.ClientsConfiguration");
    fx_rates["factoryMethod"] = json!({
        "declaringClass": "com.example.orders.house.ClientsConfiguration",
        "name": "fxRates",
        "parameterTypes": ["RemoteClients"],
        "annotations": [
            annotation("org.springframework.context.annotation.Bean", 0, json!({})),
            annotation(REMOTE_CLIENT, 0, json!({"service": "fx-rates"})),
        ],
    });
    fx_rates["dependencies"] = json!([injects("clients", "com.example.platform.RemoteClients", "remoteClients")]);
    let model = json!({
        "springFramework": "7.0.10",
        "springBoot": "4.1.2",
        "mainClass": "com.example.orders.OrdersApplication",
        "applicationPackages": ["com.example.orders"],
        "beans": [
            fx_rates,
            component("ordersService", "com.example.orders.OrdersService", vec![service.clone()], vec![]),
            component("refundPolicy", "com.example.orders.house.RefundPolicy", vec![use_case, service], vec![
                injects("rates", "com.example.orders.house.FxRates", "fxRates"),
            ]),
            component("remoteClients", "com.example.platform.RemoteClients", vec![platform.clone()], vec![]),
            component("tracing", "com.example.platform.Tracing", vec![platform], vec![
                injects("meters", "io.micrometer.core.instrument.MeterRegistry", "meterRegistry"),
            ]),
            component("meterRegistry", "io.micrometer.core.instrument.MeterRegistry", vec![], vec![]),
        ],
    });
    serde_json::from_value(model).unwrap()
}

/// The items `pipeline` draw of [`model`], by ID.
fn items(pipeline: &Pipeline) -> Map<String, Value> {
    let extraction = compose(model(), pipeline).unwrap();
    let mut items = Map::new();
    for group in ["entities", "relationships"] {
        for item in extraction[group].as_array().unwrap() {
            items.insert(item["id"].as_str().unwrap().to_owned(), item.clone());
        }
    }
    items
}

#[test]
fn a_teams_conventions_compose_on_the_default() {
    let built_in = items(&built_in());
    let extended = items(&conventions(&Options::default()));

    // The stereotype's bounded context.
    for id in [service_id("refundPolicy"), registration_id("refundPolicy")] {
        assert_eq!(built_in[&id]["data"].get("module"), None, "{id}");
        assert_eq!(extended[&id]["data"]["module"], "refunds", "{id}");
    }
    // The other team's service the client calls.
    assert!(!built_in.contains_key("remote:fx-rates"));
    assert_eq!(extended["remote:fx-rates"]["kind"], "remote-service");
    let calls = &extended["implementation:fxRates:calls:remote:fx-rates"];
    assert_eq!(
        (calls["from"].as_str(), calls["to"].as_str()),
        (Some("implementation:fxRates"), Some("remote:fx-rates"))
    );
    // A platform bean nothing injects is kept too, with the bean it injects and its dependency on it; the one the
    // client injects is kept by the built-in already.
    let meters = "implementation:tracing:dependsOn:constructor:io.micrometer.core.instrument.MeterRegistry";
    for id in [service_id("tracing"), service_id("meterRegistry"), meters.to_owned()] {
        assert!(!built_in.contains_key(&id), "{id}");
        assert!(extended.contains_key(&id), "{id}");
    }
    assert!(built_in.contains_key(&service_id("remoteClients")));

    // Everything the built-in draws is there, as the built-in draws it, but for the context the stereotype adds.
    for (id, item) in &built_in {
        let mut drawn = extended.get(id).unwrap_or_else(|| panic!("{id} is missing")).clone();
        if let Some(data) = drawn.get_mut("data").and_then(Value::as_object_mut) {
            data.remove("module");
        }
        assert_eq!(&drawn, item, "{id}");
    }
    // The composition is deterministic.
    assert_eq!(items(&conventions(&Options::default())), extended);
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let error = compose(model(), &built_in().after("beans", [contexts()])).unwrap_err().to_string();
    assert!(
        error.contains("a stage after `beans`")
            && error.contains("spring-di/select, spring-di/registrations, spring-di/dependencies, spring-di/metadata"),
        "{error}"
    );
    let without = items(&built_in().without(STAGE_DEPENDENCIES));
    assert!(!without.values().any(|item| item["kind"] == "dependsOn"));
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let error = compose(
        model(),
        &built_in()
            .before(
                "spring-di/select",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .after("beans", [contexts()]),
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("a stage after `beans`, which it doesn't have"), "{error}");
}

#[test]
fn the_first_missing_stage_is_reported_and_cannot_be_left_out() {
    let composition = || {
        built_in()
            .replace("nope", Stage::new("mine", |_| Ok(())))
            .without("missing nope")
            .before("also-nope", vec![])
    };
    let checked = format!("{:#}", composition().check().unwrap_err());
    let error = compose(model(), &composition()).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}

#[test]
fn a_stage_may_reorder_and_remove_beans() {
    let reordered = built_in().before(
        STAGE_SELECT,
        [Stage::new("reorder", |container: &mut Container| {
            container.model.beans.reverse();
            container.model.beans.retain(|bean| bean.name != "ordersService");
            Ok(())
        })],
    );
    let mut expected = items(&built_in());
    expected.retain(|id, _| !id.contains("ordersService"));
    assert_eq!(items(&reordered), expected);
}

/// Copies the directory `from` to `to`.
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to.join(entry.file_name()));
        } else {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

/// spring-di's fixture application with the conventions' annotations and the classes that use them, built with Gradle
/// and run with the user's JDK, read with the conventions: with `PROJECTIONS_NATIVE_SPRING=1` (or
/// `PROJECTIONS_NATIVE_TESTS=1`), as spring-di's native suite runs.
#[test]
fn native_conventions_read_the_applications_own_annotations() {
    if !["PROJECTIONS_NATIVE_SPRING", "PROJECTIONS_NATIVE_TESTS"]
        .iter()
        .any(|name| std::env::var(name).is_ok_and(|value| value == "1"))
    {
        return;
    }
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root: PathBuf = manifest
        .join("../../../target/spring-beans-extend-tests")
        .join(std::process::id().to_string());
    let _ = fs::remove_dir_all(&root);
    copy(&manifest.join("../spring-di/tests/fixtures/app"), &root);
    copy(&manifest.join("tests/fixtures/house"), &root);
    let definition = json!({"id": "beans", "extractor": "spring-di", "inputs": {}});
    let cx = Context::new("spring-di", testing::request(&root.canonicalize().unwrap(), definition, true)).unwrap();
    let extraction = extract(&cx, conventions).unwrap();
    let _ = fs::remove_dir_all(&root);
    let item = |group: &str, id: &str| -> Value {
        (extraction[group].as_array().unwrap().iter())
            .find(|item| item["id"] == id)
            .unwrap_or_else(|| panic!("{id} in {extraction}"))
            .clone()
    };
    assert_eq!(item("entities", &registration_id("refundPolicy"))["data"]["module"], "refunds");
    assert_eq!(item("entities", "remote:fx-rates")["label"], "fx-rates");
    item("relationships", "implementation:fxRates:calls:remote:fx-rates");
    // The stereotype is a @Service: the built-in already draws the bean, and its dependencies, as a component.
    let registration = item("entities", &registration_id("refundPolicy"));
    assert_eq!(registration["data"]["registrationKind"], "component");
    item(
        "relationships",
        "implementation:refundPolicy:dependsOn:constructor:com.example.orders.house.FxRates",
    );
}

#[test]
fn a_missing_stage_fails_before_the_build_runs() {
    // A Gradle project without a wrapper: a test context's tools are missing, so the build fails without Java.
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("../spring-di/tests/fixtures/unreachable");
    let project = project.canonicalize().unwrap();
    let definition = json!({"id": "beans", "extractor": "spring-di", "inputs": {}});
    let cx = || testing::trusted(&project, definition.clone());
    let built = format!("{:#}", extract(&cx(), defaults).unwrap_err());
    assert!(built.contains("The project's Gradle build failed"), "{built}");
    let error = format!(
        "{:#}",
        extract(&cx(), |options| defaults(options).after("beans", [contexts()])).unwrap_err()
    );
    assert!(error.contains("a stage after `beans`, which it doesn't have"), "{error}");
}
