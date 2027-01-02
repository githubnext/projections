//! The factories and helpers work as their inputs do: they reject what the definition's inputs reject, before anything
//! runs.

use projections_extractor_sdk::testing;
use projections_extractor_tetragon::{
    Helm, Kustomize, Model, Options, Pipeline, Sources, agent, agent_stage, crds, defaults, extract, kernels, kernels_stage, matching,
    options, policies, sources, sources_stage, workload_kinds, workloads, workloads_stage,
};
use serde_json::json;
use std::fs;
use std::path::Path;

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

fn selected(helm: Option<Helm>, kustomize: Option<Kustomize>, paths: Option<&[&str]>) -> Sources {
    Sources::Selected {
        helm,
        kustomize,
        paths: paths.map(|paths| paths.iter().map(|path| (*path).to_owned()).collect()),
        exclude: vec![],
    }
}

#[test]
fn each_stage_rejects_what_its_inputs_reject() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "runtime-policies", "extractor": "tetragon-policies", "inputs": {}});
    let list = |paths: &[&str]| Some(paths.iter().map(|path| (*path).to_owned()).collect::<Vec<_>>());
    let cases: Vec<(Pipeline, serde_json::Value)> = vec![
        (
            defaults(&Options::default()).replace(
                "tetragon-policies/sources",
                sources_stage(selected(Some(Helm::default()), None, None)),
            ),
            json!({"helm": {}}),
        ),
        (
            defaults(&Options::default()).replace(
                "tetragon-policies/sources",
                sources_stage(selected(None, Some(Kustomize::default()), None)),
            ),
            json!({"kustomize": {}}),
        ),
        (
            defaults(&Options::default()).replace("tetragon-policies/sources", sources_stage(selected(None, None, Some(&[])))),
            json!({"paths": []}),
        ),
        (
            defaults(&Options::default()).replace("tetragon-policies/sources", sources_stage(Sources::Rendered(String::new()))),
            json!({"renderedManifestsPath": ""}),
        ),
        (
            defaults(&Options::default()).replace("tetragon-policies/crds", crds(list(&[""]))),
            json!({"crdPath": [""]}),
        ),
        (
            defaults(&Options::default()).replace("tetragon-policies/policies", policies(Some(" ".into()))),
            json!({"namespace": " "}),
        ),
        (
            defaults(&Options::default()).replace("tetragon-policies/agent", agent_stage(Some(String::new()))),
            json!({"agentValuesPath": ""}),
        ),
        (
            defaults(&Options::default()).replace("tetragon-policies/kernels", kernels_stage(Some(String::new()))),
            json!({"kernelProfilesPath": ""}),
        ),
        (
            defaults(&Options::default()).replace(
                "tetragon-policies/workloads",
                workloads_stage(list(&["a/*.yaml", ""]), None, workload_kinds()),
            ),
            json!({"workloadPaths": ["a/*.yaml", ""]}),
        ),
    ];
    for (by_hand, inputs) in cases {
        let input = options(&json!({"inputs": inputs})).unwrap_err();
        let cx = testing::trusted(root.path(), definition.clone()).with_files(vec![]);
        let failure = extract(&cx, |_| by_hand).expect_err(&inputs.to_string());
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{inputs}");
    }
}

#[test]
fn sources_and_matching_reject_what_the_inputs_reject() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "runtime-policies", "extractor": "tetragon-policies", "inputs": {}});
    let cx = testing::trusted(root.path(), definition).with_files(vec![]);
    let helm = Helm {
        chart: Some("chart".into()),
        values: vec![String::new()],
        ..Helm::default()
    };
    let failure = sources(root.path(), &[], &selected(Some(helm), None, None), &cx).err().unwrap();
    let input = options(&json!({"inputs": {"helm": {"chart": "chart", "values": [""]}}})).unwrap_err();
    assert_eq!(format!("{failure:#}"), format!("{input:#}"));
    let failure = matching(&cx, &[], &[" ".to_owned()], "inputs.workloadPaths", false).unwrap_err();
    let input = options(&json!({"inputs": {"workloadPaths": [" "]}})).unwrap_err();
    assert_eq!(format!("{failure:#}"), format!("{input:#}"));
}

#[test]
fn a_single_crd_file_is_checked_as_a_list_of_one_is() {
    for path in ["", " "] {
        let single = options(&json!({"inputs": {"crdPath": path}})).expect_err(path);
        let list = options(&json!({"inputs": {"crdPath": [path]}})).unwrap_err();
        assert_eq!(format!("{single:#}"), format!("{list:#}"), "{path:?}");
    }
}

#[test]
fn the_workloads_stage_reads_the_workload_kinds_it_was_made_with() {
    use projections_extractor_sdk::repository_files;
    use projections_extractor_tetragon::{STAGE_WORKLOADS, WorkloadKind};
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tetragon-policies/tests/fixtures/deployment");
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().canonicalize().unwrap();
    copy(&fixture.join("after"), &root);
    let ledger = "apiVersion: platform.example.com/v1\nkind: Microservice\nmetadata:\n  name: ledger\n  namespace: payments\nspec:\n  pod:\n    spec:\n      containers:\n        - name: ledger\n          image: ledger:1\n";
    fs::write(root.join("deploy/apps/ledger.yaml"), ledger).unwrap();
    let inputs: serde_json::Value = serde_json::from_str(&fs::read_to_string(fixture.join("inputs.json")).unwrap()).unwrap();
    let given = options(&json!({"inputs": inputs})).unwrap();
    let kinds = || {
        let mut kinds = workload_kinds();
        kinds.push(WorkloadKind::new("Microservice", &["spec", "pod"]));
        kinds
    };
    let ledgers = |pipeline: Pipeline| -> usize {
        let definition = json!({"id": "runtime-policies", "extractor": "tetragon-policies", "inputs": {}});
        let cx = testing::context(&root, definition).with_files(repository_files(&root).unwrap());
        let extraction = testing::extract(&cx, |cx| extract(cx, |_| pipeline)).unwrap();
        let entities = extraction["entities"].as_array().unwrap().iter();
        entities
            .filter(|entity| entity["kind"] == "workload" && entity["label"] == "ledger")
            .count()
    };
    assert_eq!(ledgers(defaults(&given)), 0);
    let made = workloads_stage(given.workload_paths.clone(), given.namespace.clone(), kinds());
    assert_eq!(ledgers(defaults(&given).replace(STAGE_WORKLOADS, made)), 1);
}

/// What the input `inputs` (beside the deployment fixture's) fails with.
fn input_error(inputs: serde_json::Value) -> String {
    format!("{:#}", options(&json!({"inputs": inputs})).unwrap_err())
}

#[test]
fn agent_and_kernels_reject_the_paths_the_inputs_reject_before_they_read_anything() {
    // An empty revision: reading a file would fail otherwise.
    let root = tempfile::tempdir().unwrap();
    for path in ["", " ", "a\0b"] {
        let error = agent(&mut Model::default(), root.path(), path).unwrap_err();
        assert_eq!(format!("{error:#}"), input_error(json!({"agentValuesPath": path})), "{path:?}");
        let error = kernels(&mut Model::default(), root.path(), path).unwrap_err();
        assert_eq!(format!("{error:#}"), input_error(json!({"kernelProfilesPath": path})), "{path:?}");
    }
}

#[test]
fn workloads_rejects_the_globs_and_namespace_the_inputs_reject_before_it_reads_anything() {
    let root = tempfile::tempdir().unwrap();
    let files = vec!["deploy/apps/orders.yaml".to_owned()];
    let run = |patterns: serde_json::Value, namespace: Option<&str>| {
        let error = workloads(&mut Model::default(), root.path(), &files, &patterns, namespace, &workload_kinds()).unwrap_err();
        format!("{error:#}")
    };
    for patterns in [json!(3), json!(["deploy/apps/*.yaml", ""]), json!([" "]), json!(["a\0b"])] {
        assert_eq!(
            run(patterns.clone(), None),
            input_error(json!({"workloadPaths": patterns})),
            "{patterns}"
        );
    }
    for namespace in ["", " ", "a\0b"] {
        let expected = input_error(json!({"namespace": namespace, "workloadPaths": ["deploy/apps/*.yaml"]}));
        assert_eq!(run(json!(["deploy/apps/*.yaml"]), Some(namespace)), expected, "{namespace:?}");
    }
    // The namespace is checked first, as the inputs are read.
    let expected = input_error(json!({"namespace": "", "workloadPaths": [""]}));
    assert_eq!(run(json!([""]), Some("")), expected);
}

#[test]
fn a_policy_glob_beside_the_project_reads_what_it_finds() {
    let root = tempfile::tempdir().unwrap();
    for (file, text) in [
        ("packages/app/README.md", "app"),
        ("packages/shared/policy.yaml", "kind: TracingPolicy\n"),
    ] {
        fs::create_dir_all(root.path().join(file).parent().unwrap()).unwrap();
        fs::write(root.path().join(file), text).unwrap();
    }
    let definition = json!({"id": "runtime-policies", "extractor": "tetragon-policies", "inputs": {"paths": ["../shared/*.yaml"]}});
    let mut request = testing::request(root.path(), definition, true);
    request["repository"]["mode"] = json!("materialized");
    request["repository"]["project"] = json!("packages/app");
    let cx = projections_extractor_sdk::Context::new("tetragon-policies", request).unwrap();
    let files = cx.files().unwrap().to_vec();
    let (read, present) = sources(cx.root(), &files, &selected(None, None, Some(&["../shared/*.yaml"])), &cx).unwrap();
    // Present, and read: never a policy set found but left unread.
    assert!(present);
    assert_eq!(
        read.iter().map(|source| source.label.as_str()).collect::<Vec<_>>(),
        ["../shared/policy.yaml"]
    );
    // An exclusion is resolved as the inclusion is: the same glob, however it climbs, leaves out what it selects.
    let glob = "../../packages/shared/*.yaml";
    let selection = Sources::Selected {
        helm: None,
        kustomize: None,
        paths: Some(vec![glob.to_owned()]),
        exclude: vec![glob.to_owned()],
    };
    let (read, _) = sources(cx.root(), &files, &selection, &cx).unwrap();
    assert!(read.is_empty());
}
