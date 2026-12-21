//! The factories work as their inputs do: a stage made by hand rejects what the definition's inputs reject.

use projections_extractor_sdk::testing;
use projections_extractor_terraform_plan::{Pipeline, Plan, Run, extract, graph_stage, native, options, plan_stage};
use serde_json::json;

#[test]
fn the_plan_stage_rejects_what_the_inputs_reject() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "infra", "extractor": "terraform-infrastructure", "inputs": {"planJsonPath": "plan.json"}});
    let planned = |directory: &str, arguments: &[&str]| Plan::Terraform {
        terraform: "terraform".into(),
        run: Run::Planned {
            directory: directory.into(),
            arguments: arguments.iter().map(|argument| (*argument).to_owned()).collect(),
        },
    };
    for (plan, inputs) in [
        (Plan::Json(String::new()), json!({"planJsonPath": ""})),
        (
            Plan::Terraform {
                terraform: "terraform".into(),
                run: Run::Saved(" ".into()),
            },
            json!({"planPath": " "}),
        ),
        (
            Plan::Terraform {
                terraform: String::new(),
                run: Run::Saved("x.tfplan".into()),
            },
            json!({"planPath": "x.tfplan", "terraformPath": ""}),
        ),
        (planned("", &[]), json!({"directory": ""})),
        (
            planned("nope", &["-destroy"]),
            json!({"directory": "nope", "planArguments": ["-destroy"]}),
        ),
        (planned(".", &["-lock=false", ""]), json!({"planArguments": ["-lock=false", ""]})),
    ] {
        let cx = testing::context(root.path(), definition.clone()).with_files(vec![]);
        let by_hand = Pipeline::from(vec![plan_stage(plan), graph_stage()]);
        let failure = extract(&cx, |_| by_hand).expect_err(&inputs.to_string());
        let input = options(&json!({"inputs": inputs})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{inputs}");
    }
}

#[test]
fn native_rejects_what_the_inputs_reject_before_running_anything() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "infra", "extractor": "terraform-infrastructure", "inputs": {"planJsonPath": "plan.json"}});
    let cx = testing::trusted(root.path(), definition).with_files(vec![]);
    let planned = |arguments: &[&str]| Run::Planned {
        directory: "nope".into(),
        arguments: arguments.iter().map(|argument| (*argument).to_owned()).collect(),
    };
    for (terraform, run, inputs) in [
        (
            "terraform",
            planned(&["-destroy"]),
            json!({"directory": "nope", "planArguments": ["-destroy"]}),
        ),
        (
            "terraform",
            planned(&["-out=elsewhere.tfplan"]),
            json!({"directory": "nope", "planArguments": ["-out=elsewhere.tfplan"]}),
        ),
        ("terraform", planned(&[""]), json!({"directory": "nope", "planArguments": [""]})),
        (
            "",
            Run::Saved("x.tfplan".into()),
            json!({"planPath": "x.tfplan", "terraformPath": ""}),
        ),
        ("terraform", Run::Saved(" ".into()), json!({"planPath": " "})),
    ] {
        let failure = native(root.path(), terraform, &run, &cx).expect_err(&inputs.to_string());
        let input = options(&json!({"inputs": inputs})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{inputs}");
    }
}
