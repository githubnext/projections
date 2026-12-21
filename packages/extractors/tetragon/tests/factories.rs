//! The factories and helpers work as their inputs do: they reject what the definition's inputs reject, before anything
//! runs.

use projections_extractor_sdk::testing;
use projections_extractor_tetragon::{
    Helm, Kustomize, Options, Pipeline, Sources, agent_stage, crds, defaults, extract, kernels_stage, matching, options, policies, sources,
    sources_stage, workloads_stage,
};
use serde_json::json;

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
            defaults(&Options::default()).replace("tetragon-policies/workloads", workloads_stage(list(&["a/*.yaml", ""]), None)),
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
