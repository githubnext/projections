//! The factories work as their inputs do: a stage made by hand keeps the invariants the definition's inputs have.

use projections_extractor_command_results::{Command, Pipeline, Presentation, commands, entities, extract, options, run_stage};
use projections_extractor_sdk::testing;
use serde_json::{Value, json};

fn command(id: &str, label: &str, argv: &[&str]) -> Command {
    Command {
        id: id.into(),
        label: label.into(),
        presentation: Presentation::Formatted,
        argv: argv.iter().map(|argument| (*argument).to_owned()).collect(),
    }
}

/// What the commands stage made by hand from `commands` fails with.
fn failure(commands_given: Vec<Command>) -> String {
    let root = tempfile::tempdir().unwrap();
    let inputs = json!({"commands": [{"id": "version", "label": "Version", "command": ["tool"]}]});
    let definition = json!({"id": "out", "extractor": "command-output", "inputs": inputs});
    let cx = testing::trusted(root.path(), definition);
    let by_hand = Pipeline::from(vec![commands(commands_given), run_stage(), entities()]);
    format!("{:#}", extract(&cx, |_| by_hand).unwrap_err())
}

/// What `inputs.commands` fails with.
fn input_failure(commands: Value) -> String {
    format!("{:#}", options(&json!({"inputs": {"commands": commands}})).unwrap_err())
}

#[test]
fn the_commands_stage_checks_its_commands_as_inputs_commands_are() {
    let valid = json!({"id": "version", "label": "Version", "command": ["tool", "--version"]});
    let cases = [
        (vec![], json!([])),
        (
            vec![command("Version!", "Version", &["tool"])],
            json!([{"id": "Version!", "label": "Version", "command": ["tool"]}]),
        ),
        (vec![command("version", "Version", &["tool"]); 2], json!([valid, valid])),
        (
            vec![command("version", " ", &["tool"])],
            json!([{"id": "version", "label": " ", "command": ["tool"]}]),
        ),
        (
            vec![command("version", "Version", &[])],
            json!([{"id": "version", "label": "Version", "command": []}]),
        ),
        (
            vec![command("version", "Version", &["tool", ""])],
            json!([{"id": "version", "label": "Version", "command": ["tool", ""]}]),
        ),
    ];
    for (by_hand, inputs) in cases {
        assert_eq!(failure(by_hand), input_failure(inputs.clone()), "{inputs}");
    }
}
