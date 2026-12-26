//! The factories work as their inputs do: a stage made by hand keeps the invariants the definition's inputs have, and
//! starts the server where they would.

use projections_extractor_mcp::{Pipeline, Server, entities, extract, from_configuration, launch, list_stage, options, read_launch};
use projections_extractor_sdk::{Failed, Summaries, testing};
use serde_json::{Value, json};
use std::fs;

fn command(argv: &[&str], directory: Option<&str>) -> Server {
    Server::Command {
        argv: argv.iter().map(|argument| (*argument).to_owned()).collect(),
        directory: directory.map(str::to_owned),
    }
}

#[test]
fn the_launch_stage_rejects_what_the_inputs_reject() {
    let root = tempfile::tempdir().unwrap();
    let cases = [
        (None, json!({})),
        (Some(command(&[], None)), json!({"command": []})),
        (Some(command(&["node", ""], None)), json!({"command": ["node", ""]})),
        (Some(command(&["node"], Some(""))), json!({"command": ["node"], "directory": ""})),
        (
            Some(command(&["node"], Some("../elsewhere"))),
            json!({"command": ["node"], "directory": "../elsewhere"}),
        ),
        (
            Some(Server::Configuration {
                file: "../mcp.json".into(),
                server: "notes".into(),
            }),
            json!({"configuration": {"file": "../mcp.json", "server": "notes"}}),
        ),
        (
            Some(Server::Configuration {
                file: ".vscode/mcp.json".into(),
                server: String::new(),
            }),
            json!({"configuration": {"file": ".vscode/mcp.json", "server": ""}}),
        ),
    ];
    for (server, inputs) in cases {
        let definition = json!({"id": "notes", "extractor": "mcp-server", "inputs": {"command": ["node"]}});
        let cx = testing::trusted(root.path(), definition);
        let by_hand = Pipeline::from(vec![launch(server), list_stage(), entities()]);
        let failure = extract(&cx, |_| by_hand).unwrap_err();
        let input = options(&json!({"inputs": inputs})).unwrap_err();
        assert_eq!(format!("{failure:#}"), format!("{input:#}"), "{inputs}");
    }
}

#[test]
fn a_command_runs_in_its_directory_as_inputs_directory_says() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("servers/notes")).unwrap();
    let inputs = json!({"command": ["node", "server.mjs"], "directory": "servers/notes"});
    let definition = json!({"id": "notes", "extractor": "mcp-server", "inputs": inputs});
    let cx = testing::trusted(root.path(), definition.clone());
    let named = |server: &Server| -> (Value, std::path::PathBuf) {
        let launch = read_launch(&cx, Some(server)).unwrap().unwrap();
        (launch.named, launch.directory)
    };
    let built_in = named(options(&definition).unwrap().server.as_ref().unwrap());
    assert_eq!(built_in.0["directory"], "servers/notes");
    for directory in ["./servers/notes", "servers/notes/", "servers/./notes"] {
        assert_eq!(named(&command(&["node", "server.mjs"], Some(directory))), built_in, "{directory}");
    }
}

#[test]
fn from_configuration_rejects_what_the_inputs_reject_before_it_reads_anything() {
    // An empty revision: reading the configuration would fail otherwise.
    let root = tempfile::tempdir().unwrap();
    let cx = testing::trusted(root.path(), json!({"id": "notes", "extractor": "mcp-server", "inputs": {}}));
    for (file, server) in [
        ("", "notes"),
        (" ", "notes"),
        ("a\0b", "notes"),
        ("../mcp.json", "notes"),
        (".vscode/mcp.json", ""),
        (".vscode/mcp.json", " "),
        (".vscode/mcp.json", "a\0b"),
    ] {
        let inputs = json!({"configuration": {"file": file, "server": server}});
        let input = format!("{:#}", options(&json!({"inputs": inputs})).unwrap_err());
        assert_eq!(
            format!("{:#}", from_configuration(&cx, file, server).unwrap_err()),
            input,
            "{inputs}"
        );
    }
}

#[test]
fn from_configuration_reads_the_file_as_inputs_configuration_names_it() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join(".vscode")).unwrap();
    let configuration = r#"{"servers": {"notes": {"type": "stdio", "command": "node", "args": ["server.mjs"]}}}"#;
    fs::write(root.path().join(".vscode/mcp.json"), configuration).unwrap();
    let cx = testing::trusted(root.path(), json!({"id": "notes", "extractor": "mcp-server", "inputs": {}}));
    let named = from_configuration(&cx, ".vscode/mcp.json", "notes").unwrap().named;
    for file in ["./.vscode/mcp.json", ".vscode//mcp.json", ".vscode/./mcp.json"] {
        assert_eq!(from_configuration(&cx, file, "notes").unwrap().named, named, "{file}");
    }
    // What a valid configuration then can't read is summarized as the built-in summarizes it.
    let missing = Failed::summarized(&from_configuration(&cx, ".mcp.json", "notes").unwrap_err(), Summaries::Sdk);
    assert_eq!(
        missing.summary,
        "The MCP configuration can't be read: make inputs.configuration.file a regular text file"
    );
    let unknown = Failed::summarized(&from_configuration(&cx, ".vscode/mcp.json", "tasks").unwrap_err(), Summaries::Sdk);
    assert!(
        unknown
            .summary
            .starts_with("The MCP configuration doesn't list inputs.configuration.server"),
        "{}",
        unknown.summary
    );
}

#[test]
fn a_definition_naming_no_server_is_summarized_in_the_built_ins_own_words() {
    let failed = Failed::summarized(&options(&json!({"inputs": {}})).unwrap_err(), Summaries::Sdk);
    assert_eq!(
        failed.summary,
        "No MCP server is named: set inputs.command to the server's program and arguments, or inputs.configuration to a server an MCP configuration lists"
    );
    assert!(failed.first.unwrap().message.contains("inputs.command (the server's argv)"));
}
