//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's conventions composed on top of the
//! built-in's default composition, through the public library alone, without changing the built-in. Its stages are the
//! examples the README's "Extending" section shows.

use projections_extractor_sdk::{repository_files, testing};
use projections_extractor_tetragon::{
    Options, Pipeline, STAGE_POLICIES, STAGE_WORKLOADS, Stage, WorkloadKind, defaults, extract, workload_kinds, workloads_stage,
};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

/// The team's platform runs services as its own `Microservice` resources, whose pod template is `spec.pod`.
fn microservices() -> Vec<WorkloadKind> {
    let mut kinds = workload_kinds();
    kinds.push(WorkloadKind::new("Microservice", &["spec", "pod"]));
    kinds
}

/// The team's convention: a policy's `security.example.com/owner` annotation names the team that owns it.
fn owners() -> Stage {
    Stage::new("owners", |database| {
        let model = &mut database.model;
        for entity in model.entities.iter_mut().filter(|entity| entity["kind"] == "policy") {
            let id = entity["id"].as_str().unwrap_or_default();
            let annotations = &model.resources[id]["metadata"]["annotations"];
            if let Some(owner) = annotations["security.example.com/owner"].as_str() {
                entity["data"]["owner"] = owner.into();
            }
        }
        Ok(())
    })
}

/// The conventions on top of the built-in: a stage after the policies stage, and the workloads stage made with the
/// team's workload kinds.
fn compose(options: &Options) -> Pipeline {
    defaults(options).after(STAGE_POLICIES, [owners()]).replace(
        STAGE_WORKLOADS,
        workloads_stage(options.workload_paths.clone(), options.namespace.clone(), microservices()),
    )
}

const LEDGER: &str = "apiVersion: platform.example.com/v1
kind: Microservice
metadata:
  name: ledger
  namespace: payments
spec:
  pod:
    metadata:
      labels:
        app.kubernetes.io/part-of: payments
    spec:
      containers:
        - name: ledger
          image: ghcr.io/example/ledger:2.1.0
";

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        match entry.file_type().unwrap().is_dir() {
            true => copy(&entry.path(), &to.join(entry.file_name())),
            false => {
                fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
            }
        }
    }
}

/// The extraction `pipeline` make of the deployment fixture's head, with the team's `Microservice` and an owner on
/// `protect-credentials`.
fn extraction(compose: impl FnOnce(&Options) -> Pipeline) -> Value {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tetragon-policies/tests/fixtures/deployment");
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().canonicalize().unwrap();
    copy(&fixture.join("after"), &root);
    fs::write(root.join("deploy/apps/ledger.yaml"), LEDGER).unwrap();
    let policy = root.join("deploy/tetragon/protect-credentials.yaml");
    let text = fs::read_to_string(&policy).unwrap().replace(
        "  name: protect-credentials\n",
        "  name: protect-credentials\n  annotations:\n    security.example.com/owner: platform-security\n",
    );
    fs::write(&policy, text).unwrap();
    let inputs: Value = serde_json::from_str(&fs::read_to_string(fixture.join("inputs.json")).unwrap()).unwrap();
    let definition = json!({"id": "runtime-policies", "extractor": "tetragon-policies", "inputs": inputs});
    let cx = testing::context(&root, definition).with_files(repository_files(&root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose)).unwrap()
}

fn entities<'a>(extraction: &'a Value, kind: &str, label: &str) -> Vec<&'a Value> {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| entity["kind"] == kind && entity["label"] == label)
        .collect()
}

#[test]
fn a_teams_workload_kind_and_owner_annotation_compose_on_the_default() {
    let built_in = extraction(defaults);
    let extended = extraction(compose);

    // The built-in doesn't know the team's resource or annotation.
    assert!(entities(&built_in, "workload", "ledger").is_empty());
    let policy = entities(&built_in, "policy", "protect-credentials")[0];
    assert!(policy["data"].get("owner").is_none());

    let ledger = entities(&extended, "workload", "ledger");
    assert_eq!(ledger.len(), 1);
    assert_eq!(ledger[0]["data"]["resource"], "Microservice");
    assert_eq!(ledger[0]["data"]["namespace"], "payments");
    let ledger_id = ledger[0]["id"].clone();
    let covering: Vec<&Value> = extended["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|edge| edge["kind"] == "covers" && edge["to"] == ledger_id)
        .map(|edge| &edge["from"])
        .collect();
    // `protect-credentials` selects the payments pods, and `shell-guard` is namespaced in payments.
    assert_eq!(
        covering,
        [
            &json!("policy:tetragon:TracingPolicyNamespaced:payments:shell-guard"),
            &policy["id"]
        ]
    );
    assert_eq!(
        entities(&extended, "policy", "protect-credentials")[0]["data"]["owner"],
        "platform-security"
    );

    // Everything else is as the built-in draws it: the same entities, relationships and metadata.
    let mut restored = extended.clone();
    restored["entities"]
        .as_array_mut()
        .unwrap()
        .retain(|entity| entity["id"] != ledger_id);
    restored["relationships"]
        .as_array_mut()
        .unwrap()
        .retain(|edge| edge["to"] != ledger_id);
    for entity in restored["entities"].as_array_mut().unwrap() {
        if let Some(data) = entity["data"].as_object_mut() {
            data.remove("owner");
        }
    }
    assert_eq!(restored, built_in);
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let scratch = tempfile::tempdir().unwrap();
    let definition = json!({"id": "runtime-policies", "extractor": "tetragon-policies", "inputs": {}});
    let cx = testing::context(scratch.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| defaults(options).before("rules", [owners()]))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a stage before `rules`") && error.contains("tetragon-policies/sources, tetragon-policies/crds, tetragon-policies/policies, tetragon-policies/agent, tetragon-policies/kernels, tetragon-policies/workloads"),
        "{error}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let scratch = tempfile::tempdir().unwrap();
    let definition = json!({"id": "runtime-policies", "extractor": "tetragon-policies", "inputs": {}});
    let cx = testing::context(scratch.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| {
        defaults(options)
            .before(
                "tetragon-policies/sources",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .before("rules", [owners()])
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("a stage before `rules`, which it doesn't have"), "{error}");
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
    let scratch = tempfile::tempdir().unwrap();
    let definition = json!({"id": "runtime-policies", "extractor": "tetragon-policies", "inputs": {}});
    let cx = testing::context(scratch.path(), definition).with_files(vec![]);
    let error = extract(&cx, composition).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}

#[test]
fn the_inputs_are_read_before_the_composition_is_checked() {
    let scratch = tempfile::tempdir().unwrap();
    let definition = json!({"id": "runtime-policies", "extractor": "tetragon-policies", "inputs": {"namespace": 5}});
    let cx = || testing::context(scratch.path(), definition.clone()).with_files(vec![]);
    // The composition is made from the inputs, so `inputs.namespace`, which isn't a name, fails first.
    let read = format!("{:#}", extract(&cx(), defaults).unwrap_err());
    assert!(read.contains("inputs.namespace"), "{read}");
    let error = format!(
        "{:#}",
        extract(&cx(), |options| defaults(options).before("rules", [owners()])).unwrap_err()
    );
    assert_eq!(error, read);
}
