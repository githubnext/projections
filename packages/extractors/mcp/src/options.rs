//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::{Context as _, Result, bail, ensure};
use projections_extractor_sdk::{array, object, repository_path, text};
use serde_json::{Value, json};

/// How the definition starts the server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Server {
    /// `inputs.command`, an argv run in `inputs.directory` (the project's root when `None`).
    Command { argv: Vec<String>, directory: Option<String> },
    /// `inputs.configuration`: the server `server` that the MCP client configuration `file` in the project names.
    Configuration { file: String, server: String },
}

/// The built-in's inputs, the part [`crate::launch`] takes. The default names no server, so the launch stage fails, as
/// a definition that names none does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub server: Option<Server>,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: exactly one of
/// `inputs.command` and `inputs.configuration`, the first that isn't valid the error.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let named = |name: &str| inputs.get(name).is_some_and(|value| !value.is_null());
    let server = match (named("command"), named("configuration")) {
        (true, false) => {
            let argv = arguments(&inputs["command"], "inputs.command")?;
            ensure!(!argv.is_empty(), "inputs.command must be a nonempty argv array without NULs");
            let directory = match inputs.get("directory") {
                None | Some(Value::Null) => None,
                Some(value) => Some(text(value, "inputs.directory")?.to_owned()),
            };
            Server::Command { argv, directory }
        }
        (false, true) => {
            ensure!(
                !named("directory"),
                "inputs.directory applies only to inputs.command; a configuration says where its server runs"
            );
            let configuration = object(&inputs["configuration"], "inputs.configuration")?;
            let file = text(configuration.get("file").unwrap_or(&Value::Null), "inputs.configuration.file")?.to_owned();
            let server = text(configuration.get("server").unwrap_or(&Value::Null), "inputs.configuration.server")?.to_owned();
            Server::Configuration { file, server }
        }
        (true, true) => bail!("inputs.command and inputs.configuration both name a server; name one"),
        (false, false) => bail!(NO_SERVER),
    };
    checked(&server)?;
    Ok(Options { server: Some(server) })
}

/// What a definition that names no server fails with.
pub(crate) const NO_SERVER: &str = "mcp-server needs inputs.command (the server's argv) or inputs.configuration ({\"file\": \".vscode/mcp.json\", \"server\": \"<name>\"})";

/// An argv: nonempty strings without NULs.
fn arguments(value: &Value, label: &str) -> Result<Vec<String>> {
    array(value, label)?
        .iter()
        .map(|argument| {
            argument
                .as_str()
                .filter(|argument| !argument.is_empty() && !argument.contains('\0'))
                .map(str::to_owned)
                .with_context(|| format!("{label} must be an array of nonempty strings without NULs"))
        })
        .collect()
}

/// `server`, checked as its inputs are, with its paths as repository paths: the command's directory (`""` for the
/// project's root), or the configuration file.
pub(crate) fn checked(server: &Server) -> Result<String> {
    let nonempty = |value: &str, label: &str| text(&json!(value), label).map(|_| ());
    match server {
        Server::Command { argv, directory } => {
            arguments(&json!(argv), "inputs.command")?;
            ensure!(!argv.is_empty(), "inputs.command must be a nonempty argv array without NULs");
            match directory {
                Some(directory) => {
                    nonempty(directory, "inputs.directory")?;
                    repository_path(directory)
                }
                None => Ok(String::new()),
            }
        }
        Server::Configuration { file, server } => {
            nonempty(file, "inputs.configuration.file")?;
            nonempty(server, "inputs.configuration.server")?;
            repository_path(file)
        }
    }
}
