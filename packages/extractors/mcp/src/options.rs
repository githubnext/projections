//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::failure::failing;
use anyhow::{Context as _, Result, anyhow};
use projections_extractor_sdk::{Diagnostic, array, fail, object, repository_path, text};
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
            let argv = command(&inputs["command"])?;
            let directory = match inputs.get("directory") {
                None | Some(Value::Null) => None,
                Some(value) => Some(text(value, "inputs.directory").map_err(invalid_directory)?.to_owned()),
            };
            Server::Command { argv, directory }
        }
        (false, true) => {
            if named("directory") {
                return Err(fail(
                    "inputs.directory applies only to inputs.command: remove it, since a configuration says where its server runs",
                    Some(Diagnostic::new(
                        "inputs.directory applies only to inputs.command; a configuration says where its server runs",
                    )),
                ));
            }
            let configuration = object(&inputs["configuration"], "inputs.configuration").map_err(invalid_configuration)?;
            let field = |name: &str| {
                text(
                    configuration.get(name).unwrap_or(&Value::Null),
                    &format!("inputs.configuration.{name}"),
                )
                .map(str::to_owned)
                .map_err(invalid_configuration)
            };
            Server::Configuration {
                file: field("file")?,
                server: field("server")?,
            }
        }
        (true, true) => {
            return Err(fail(
                "inputs.command and inputs.configuration both name a server: keep one",
                Some(Diagnostic::new(
                    "inputs.command and inputs.configuration both name a server; name one",
                )),
            ));
        }
        (false, false) => return Err(no_server()),
    };
    checked(&server)?;
    Ok(Options { server: Some(server) })
}

/// What a definition that names no server fails with.
const NO_SERVER: &str = "mcp-server needs inputs.command (the server's argv) or inputs.configuration ({\"file\": \".vscode/mcp.json\", \"server\": \"<name>\"})";

/// The failure of a definition, or a launch stage, that names no server.
pub(crate) fn no_server() -> anyhow::Error {
    fail(
        "No MCP server is named: set inputs.command to the server's program and arguments, or inputs.configuration to a server an MCP configuration lists",
        Some(Diagnostic::new(NO_SERVER)),
    )
}

/// `inputs.command`, the server's argv: a nonempty array of nonempty strings without NULs.
fn command(value: &Value) -> Result<Vec<String>> {
    let argv = arguments(value, "inputs.command").map_err(invalid_command)?;
    if argv.is_empty() {
        return Err(invalid_command(anyhow!(
            "inputs.command must be a nonempty argv array without NULs"
        )));
    }
    Ok(argv)
}

/// The failure of an `inputs.command` that isn't an argv, for `error`.
fn invalid_command(error: anyhow::Error) -> anyhow::Error {
    failing(
        "inputs.command isn't the server's program and arguments: set it to an array of them, such as [\"node\", \"server.js\"]",
        None,
        error,
    )
}

/// The failure of an `inputs.directory` that isn't a directory in the repository, for `error`.
fn invalid_directory(error: anyhow::Error) -> anyhow::Error {
    failing(
        "inputs.directory isn't a directory in the repository: set it to where the server runs, relative to the project",
        None,
        error,
    )
}

/// The failure of an `inputs.configuration` that doesn't name a server in a configuration file, for `error`.
fn invalid_configuration(error: anyhow::Error) -> anyhow::Error {
    failing(
        "inputs.configuration doesn't name a server in an MCP configuration: set it to {\"file\": \".vscode/mcp.json\", \"server\": \"<name>\"}",
        None,
        error,
    )
}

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
            command(&json!(argv))?;
            match directory {
                Some(directory) => nonempty(directory, "inputs.directory")
                    .and_then(|()| repository_path(directory))
                    .map_err(invalid_directory),
                None => Ok(String::new()),
            }
        }
        Server::Configuration { file, server } => {
            nonempty(file, "inputs.configuration.file").map_err(invalid_configuration)?;
            nonempty(server, "inputs.configuration.server").map_err(invalid_configuration)?;
            repository_path(file).map_err(invalid_configuration)
        }
    }
}

/// The definition's inputs as a Starlark script's `pipeline(options, inputs)` receives them (experimental): all of them,
/// the built-in's own and any the script reads for its own settings, untouched.
#[cfg(feature = "scripts")]
pub(crate) fn script_inputs(definition: &Value) -> Value {
    match &definition["inputs"] {
        Value::Null => serde_json::json!({}),
        inputs => inputs.clone(),
    }
}

/// The [`Options`] a script's stage factory is given, read and checked as the inputs of the same names are, so a
/// factory fails as the definition would: a `None` is left unset.
#[cfg(feature = "scripts")]
pub(crate) fn stage_options(given: &Value) -> Result<Options> {
    let inputs: serde_json::Map<String, Value> = given
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, value)| !value.is_null())
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    options(&serde_json::json!({ "inputs": inputs }))
}
