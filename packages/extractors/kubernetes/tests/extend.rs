//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's cluster conventions composed on top
//! of the built-in's default composition, through the public library alone, without changing the built-in. Its stages
//! are the example the README's "Extending" section shows.

use projections_extractor_kubernetes::{
    Manifest, Options, Pipeline, Reference, STAGE_ACCESS, Stage, collect, defaults, extract, object_id,
};
use projections_extractor_sdk::{Scratch, testing};
use serde_json::{Map, Value};

/// An owned workload that reads a Secret which a custom resource creates, and an object of a local tool.
const MANIFESTS: &str = "\
apiVersion: apps/v1
kind: Deployment
metadata: {name: api, namespace: shop, annotations: {example.com/owner: payments}}
spec: {template: {spec: {containers: [{name: api, envFrom: [{secretRef: {name: db}}]}]}}}
---
apiVersion: v1
kind: Secret
metadata: {name: db, namespace: shop}
---
apiVersion: vault.example.com/v1
kind: VaultSecret
metadata: {name: db, namespace: shop}
spec: {target: db}
---
apiVersion: v1
kind: ConfigMap
metadata: {name: local, namespace: shop, annotations: {example.com/local: 'true'}}
";

/// The team's conventions: an object's owner annotation is a field of its own, a VaultSecret refers to the Secret it
/// creates, and an object only for local use isn't shown.
fn conventions() -> Stage {
    Stage::new("conventions", |cluster| {
        let (mut local, mut creates) = (vec![], vec![]);
        for resource in &mut cluster.resources {
            let Some(object) = &resource.object else { continue };
            if object.annotation("example.com/local") == Some("true") {
                local.push(object.id());
            }
            if object.kind() == "VaultSecret"
                && let Some(target) = object.value["spec"]["target"].as_str()
            {
                creates.push(Reference {
                    from: object.id(),
                    to: object_id("", "Secret", object.namespace.as_deref(), target),
                    attribute: "spec.target".into(),
                });
            }
            if let Some(owner) = object.annotation("example.com/owner") {
                resource.entity["data"]["owner"] = owner.into();
            }
        }
        cluster.refer(creates);
        for id in local {
            cluster.remove(&id);
        }
        Ok(())
    })
}

/// The extraction `pipeline` make: its entities by ID, and its relationships as `from -> to`.
fn extraction(pipeline: Pipeline) -> (Map<String, Value>, Vec<String>) {
    let (extraction, _) = extract(&[Manifest::selected("shop.yaml", MANIFESTS.to_owned())], None, pipeline).unwrap();
    let entities = extraction["entities"].as_array().unwrap();
    let relationships = extraction["relationships"].as_array().unwrap();
    (
        entities
            .iter()
            .map(|entity| (entity["id"].as_str().unwrap().to_owned(), entity.clone()))
            .collect(),
        relationships
            .iter()
            .map(|edge| format!("{} -> {}", edge["from"].as_str().unwrap(), edge["to"].as_str().unwrap()))
            .collect(),
    )
}

#[test]
fn a_teams_cluster_conventions_compose_on_the_default() {
    let (mut built_in, mut built_in_relationships) = extraction(defaults(&Options::default()));
    let (mut extended, mut relationships) = extraction(defaults(&Options::default()).after(STAGE_ACCESS, [conventions()]));

    let api = extended.get_mut("apps/Deployment:shop/api").unwrap();
    assert_eq!(api["data"].as_object_mut().unwrap().remove("owner"), Some("payments".into()));

    let created = "vault.example.com/VaultSecret:shop/db -> Secret:shop/db";
    assert!(relationships.iter().any(|edge| edge == created), "{relationships:?}");
    relationships.retain(|edge| edge != created);

    // The local object is gone, with its namespace's relationship to it.
    assert!(built_in.remove("ConfigMap:shop/local").is_some());
    built_in_relationships.retain(|edge| !edge.contains("ConfigMap:shop/local"));

    // Everything else is as the built-in reads it.
    assert_eq!(extended, built_in);
    assert_eq!(relationships, built_in_relationships);
}

#[test]
fn removing_a_namespace_removes_what_is_in_it() {
    let drop = Stage::new("drop", |cluster| {
        cluster.remove("Namespace:shop");
        Ok(())
    });
    let (entities, relationships) = extraction(defaults(&Options::default()).after(STAGE_ACCESS, [drop]));
    assert!(entities.is_empty() && relationships.is_empty(), "{entities:?} {relationships:?}");
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let manifests = [Manifest::selected("shop.yaml", MANIFESTS.to_owned())];
    let error = extract(&manifests, None, defaults(&Options::default()).before("services", [conventions()]))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a stage before `services`") && error.contains("kubernetes-resources/namespaces, kubernetes-resources/networking, kubernetes-resources/workloads, kubernetes-resources/scaling, kubernetes-resources/access"),
        "{error}"
    );

    // Reading a rendered manifest that isn't YAML fails, but the composition's failure comes first.
    let unreadable = [Manifest::rendered("rendered.yaml", "kind: [".to_owned())];
    assert!(extract(&unreadable, None, defaults(&Options::default())).is_err());
    let error = extract(&unreadable, None, defaults(&Options::default()).before("services", [conventions()]))
        .unwrap_err()
        .to_string();
    assert!(error.contains("a stage before `services`"), "{error}");
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails_before_a_manifest_is_read() {
    // A rendered manifest that isn't UTF-8, which reading fails on.
    let root = Scratch::temporary("kubernetes-compose").unwrap();
    std::fs::write(root.0.join("rendered.yaml"), [0xff, 0xfe, b'\n']).unwrap();
    let definition = serde_json::json!({"id": "k8s", "inputs": {"renderedManifestsPath": "rendered.yaml"}});
    let cx = testing::context(&root.0, definition);
    assert!(collect(&cx, defaults).is_err());
    let error = collect(&cx, |options| defaults(options).before("services", [conventions()]))
        .unwrap_err()
        .to_string();
    assert!(error.contains("a stage before `services`"), "{error}");
}
