//! How the server starts: the command the definition names (`inputs.command`), or the stdio server an MCP client
//! configuration in the repository names (`inputs.configuration`), the way a person's editor starts it.

use crate::failure::failing;
use crate::options::{self, Server};
use anyhow::{Context as _, Result, bail, ensure};
use projections_extractor_sdk::{Context, array, object, parse_json, text};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The MCP client configurations in a repository that name its servers, and the key each lists them under:
/// VS Code's workspace configuration, then the project-scoped ones Claude Code and Cursor read.
pub const CONFIGURATION_FILES: [(&str, &str); 3] = [
    (".vscode/mcp.json", "servers"),
    (".mcp.json", "mcpServers"),
    (".cursor/mcp.json", "mcpServers"),
];

/// How to start one server, resolved for the revision examined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    /// The program, as the configuration names it; a relative path with a separator is resolved from [`Launch::directory`].
    pub program: String,
    pub arguments: Vec<String>,
    /// Where it runs: an absolute directory in the revision.
    pub directory: PathBuf,
    /// Variables its configuration sets, beside the extractor's standard environment and those the definition grants.
    pub environment: BTreeMap<String, String>,
    /// How the definition named it, as the extraction's metadata records it: never with the revision's own paths.
    pub named: Value,
}

impl Launch {
    /// The program and its arguments, the program resolved from the directory when it is a relative path.
    pub fn argv(&self) -> Vec<String> {
        let program = if is_relative_path(&self.program) {
            self.directory.join(&self.program).to_string_lossy().into_owned()
        } else {
            self.program.clone()
        };
        std::iter::once(program).chain(self.arguments.iter().cloned()).collect()
    }
}

/// Whether `program` is a path relative to where it runs (`./bin/server`, `bin/server`) rather than a name `PATH` finds.
fn is_relative_path(program: &str) -> bool {
    program.contains(['/', '\\']) && !Path::new(program).is_absolute()
}

/// How `server` starts ([`Options::server`](crate::Options::server)), checked as its inputs are: a command run in its
/// directory (the project's root by default), or a server an MCP client configuration in the project names. `None`
/// when the revision lacks what it names (the configuration file, or the command's directory): it predates the server,
/// or the server was removed, so there is nothing to start and the extraction is absent ([`Context::subject_exists`]).
/// No server fails, as a definition that names none does.
pub fn read_launch(cx: &Context, server: Option<&Server>) -> Result<Option<Launch>> {
    let Some(server) = server else {
        return Err(options::no_server());
    };
    let path = options::checked(server)?;
    match server {
        Server::Command { argv, .. } => {
            let mut named = json!({"command": argv});
            if !path.is_empty() {
                let exists = cx.subject_exists(&path).map_err(|error| {
                    failing(
                        "inputs.directory is outside the projection: name a directory in its project and scope",
                        None,
                        error,
                    )
                })?;
                if !exists {
                    return Ok(None);
                }
                named["directory"] = json!(path);
            }
            Ok(Some(Launch {
                program: argv[0].clone(),
                arguments: argv[1..].to_vec(),
                directory: cx.root().join(&path),
                environment: BTreeMap::new(),
                named,
            }))
        }
        Server::Configuration { file, server } => {
            let exists = cx.subject_exists(&path).map_err(|error| {
                failing(
                    "inputs.configuration.file is outside the projection: name a file in its project and scope",
                    None,
                    error,
                )
            })?;
            if !exists {
                return Ok(None);
            }
            from_configuration(cx, file, server).map(Some)
        }
    }
}

/// The server `server` that the MCP client configuration `file` (project-relative) names, resolved. Both are checked as
/// `inputs.configuration`'s are ([`options::checked`]), and the file normalized as its path is, before anything is
/// read.
pub fn from_configuration(cx: &Context, file: &str, server: &str) -> Result<Launch> {
    let file = options::checked(&Server::Configuration {
        file: file.to_owned(),
        server: server.to_owned(),
    })?;
    let source = cx.read_source(&file).map_err(|error| {
        failing(
            "The MCP configuration can't be read: make inputs.configuration.file a regular text file",
            Some(&file),
            error,
        )
    })?;
    let configuration = parse_jsonc(&source).map_err(|error| {
        failing(
            "The MCP configuration doesn't parse as JSON with comments: fix it",
            Some(&file),
            error,
        )
    })?;
    let entry = server_entry(&configuration, server).map_err(|error| {
        failing(
            "The MCP configuration doesn't list inputs.configuration.server as a server this extractor can start: fix the entry, or name another",
            Some(&file),
            error,
        )
    })?;
    let variables = Variables {
        root: cx.root(),
        granted: cx.environment(&cx.granted()?),
    };
    let resolve = |value: &str| {
        variables.resolve(value).map_err(|error| {
            failing(
                "The MCP configuration uses a variable this extractor can't resolve: grant it in execution.environment, or write its value in the configuration",
                Some(&file),
                error,
            )
        })
    };
    let program = resolve(entry.command)?;
    let arguments = entry
        .arguments
        .iter()
        .map(|argument| resolve(argument))
        .collect::<Result<Vec<_>>>()?;
    let directory = match entry.directory {
        Some(directory) => {
            let resolved = PathBuf::from(resolve(directory)?);
            if resolved.is_absolute() {
                resolved
            } else {
                cx.root().join(resolved)
            }
        }
        None => cx.root().to_path_buf(),
    };
    let environment = entry
        .environment
        .iter()
        .map(|(name, value)| Ok((name.clone(), resolve(value)?)))
        .collect::<Result<BTreeMap<_, _>>>()?;
    Ok(Launch {
        program,
        arguments,
        directory,
        environment,
        named: json!({"configuration": file, "server": server}),
    })
}

/// One stdio server as a client configuration declares it, before its variables are resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerEntry<'a> {
    pub command: &'a str,
    pub arguments: Vec<&'a str>,
    pub directory: Option<&'a str>,
    pub environment: BTreeMap<String, &'a str>,
}

/// The servers a parsed client configuration lists, under `servers` (VS Code) or `mcpServers` (Claude Code, Cursor).
pub fn servers(configuration: &Value) -> Option<&Map<String, Value>> {
    configuration
        .get("servers")
        .and_then(Value::as_object)
        .or_else(|| configuration.get("mcpServers").and_then(Value::as_object))
}

/// The stdio server named `name` in a parsed client configuration: one with a `command`, whose `type`, if any, is
/// `stdio`. A server the configuration reaches over HTTP isn't started.
pub fn server_entry<'a>(configuration: &'a Value, name: &str) -> Result<ServerEntry<'a>> {
    let listed = servers(configuration).context("it lists no servers (expected \"servers\" or \"mcpServers\")")?;
    let names = || listed.keys().map(String::as_str).collect::<Vec<_>>().join(", ");
    let entry = listed
        .get(name)
        .with_context(|| format!("it names no server {name:?}; it names {}", names()))?;
    stdio_entry(entry).with_context(|| format!("server {name:?}"))
}

/// A configuration's server entry as a stdio server, or why it isn't one.
pub fn stdio_entry(entry: &Value) -> Result<ServerEntry<'_>> {
    let entry = object(entry, "server")?;
    if let Some(kind) = entry.get("type").and_then(Value::as_str) {
        ensure!(kind == "stdio", "is a {kind} server; mcp-server starts stdio servers");
    }
    let command = entry
        .get("command")
        .and_then(Value::as_str)
        .filter(|command| !command.is_empty() && !command.contains('\0'))
        .context("has no command to start it with (mcp-server starts stdio servers)")?;
    let arguments = match entry.get("args") {
        None | Some(Value::Null) => vec![],
        Some(values) => array(values, "args")?
            .iter()
            .map(|argument| {
                argument
                    .as_str()
                    .filter(|argument| !argument.contains('\0'))
                    .context("args must be strings")
            })
            .collect::<Result<_>>()?,
    };
    let directory = match entry.get("cwd") {
        None | Some(Value::Null) => None,
        Some(value) => Some(text(value, "cwd")?),
    };
    let environment = match entry.get("env") {
        None | Some(Value::Null) => BTreeMap::new(),
        Some(values) => object(values, "env")?
            .iter()
            .map(|(name, value)| Ok((name.clone(), value.as_str().context("env values must be strings")?)))
            .collect::<Result<_>>()?,
    };
    ensure!(
        entry.get("envFile").is_none_or(Value::is_null),
        "reads its environment from an envFile, which mcp-server doesn't read; set the variables in env or grant them in execution.environment"
    );
    Ok(ServerEntry {
        command,
        arguments,
        directory,
        environment,
    })
}

/// What a configuration's `${…}` variables stand for when the extractor starts the server.
struct Variables<'a> {
    root: &'a Path,
    granted: BTreeMap<String, String>,
}

impl Variables<'_> {
    /// `value` with each variable replaced: `${workspaceFolder}` and `${workspaceFolderBasename}` are the project's
    /// directory; `${env:NAME}`, `${NAME}` and `${NAME:-default}` a variable of the extractor's environment, which the
    /// definition grants. Any other (`${input:…}`, which asks a person) can't be resolved.
    fn resolve(&self, value: &str) -> Result<String> {
        let mut resolved = String::new();
        let mut rest = value;
        while let Some(start) = rest.find("${") {
            resolved.push_str(&rest[..start]);
            let after = &rest[start + 2..];
            let end = after.find('}').with_context(|| format!("{value:?} has an unclosed ${{"))?;
            resolved.push_str(&self.variable(&after[..end])?);
            rest = &after[end + 1..];
        }
        resolved.push_str(rest);
        Ok(resolved)
    }

    fn variable(&self, name: &str) -> Result<String> {
        match name {
            "workspaceFolder" => return Ok(self.root.to_string_lossy().into_owned()),
            "workspaceFolderBasename" => {
                return Ok(self
                    .root
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default());
            }
            _ => {}
        }
        let (variable, fallback) = match name.strip_prefix("env:") {
            Some(variable) => (variable, None),
            None => match name.split_once(":-") {
                Some((variable, fallback)) => (variable, Some(fallback)),
                None => (name, None),
            },
        };
        let is_name = !variable.is_empty() && variable.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        ensure!(
            is_name,
            "${{{name}}} can't be resolved without a person (mcp-server resolves ${{workspaceFolder}} and environment variables)"
        );
        match (self.granted.get(variable), fallback) {
            (Some(value), _) => Ok(value.clone()),
            (None, Some(fallback)) => Ok(fallback.to_owned()),
            (None, None) => bail!("the server reads ${{{name}}}; grant {variable} in the definition's execution.environment"),
        }
    }
}

/// Parses JSON with comments and trailing commas (JSONC), as MCP client configurations are written.
pub fn parse_jsonc(source: &str) -> Result<Value> {
    parse_json(&strip_jsonc(source))
}

/// `source` without its comments and the commas before a closing bracket, strings left as they are.
fn strip_jsonc(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut chars = source.chars().peekable();
    // Where the last comma was written, while only whitespace and comments have followed it.
    let mut pending_comma: Option<usize> = None;
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                pending_comma = None;
                out.push(c);
                while let Some(c) = chars.next() {
                    out.push(c);
                    match c {
                        '\\' => out.extend(chars.next()),
                        '"' => break,
                        _ => {}
                    }
                }
            }
            '/' if chars.peek() == Some(&'/') => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut previous = '\0';
                for c in chars.by_ref() {
                    if previous == '*' && c == '/' {
                        break;
                    }
                    if c == '\n' {
                        out.push('\n');
                    }
                    previous = c;
                }
                out.push(' ');
            }
            ',' => {
                pending_comma = Some(out.len());
                out.push(c);
            }
            '}' | ']' => {
                if let Some(at) = pending_comma.take() {
                    out.replace_range(at..=at, " ");
                }
                out.push(c);
            }
            c if c.is_whitespace() => out.push(c),
            c => {
                pending_comma = None;
                out.push(c);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jsonc_drops_comments_and_trailing_commas_but_not_strings() {
        let parsed = parse_jsonc(
            "{\n  // the servers\n  \"servers\": {\"a\": {\"command\": \"node\", /* why */ \"args\": [\"//x\", \"a,]\",],},},\n}",
        )
        .unwrap();
        assert_eq!(parsed, json!({"servers": {"a": {"command": "node", "args": ["//x", "a,]"]}}}));
    }

    #[test]
    fn only_stdio_servers_with_a_command_are_started() {
        let configuration = json!({"mcpServers": {
            "local": {"command": "node", "args": ["server.mjs"], "env": {"MODE": "test"}, "cwd": "server"},
            "remote": {"type": "http", "url": "https://example.com/mcp"},
            "bare": {"type": "stdio"},
        }});
        let local = server_entry(&configuration, "local").unwrap();
        assert_eq!(
            (
                local.command,
                local.arguments,
                local.directory,
                local.environment.get("MODE").copied()
            ),
            ("node", vec!["server.mjs"], Some("server"), Some("test"))
        );
        let error = |name| format!("{:#}", server_entry(&configuration, name).unwrap_err());
        assert!(error("remote").contains("is a http server"), "{}", error("remote"));
        assert!(error("bare").contains("has no command"), "{}", error("bare"));
        assert!(
            error("missing").contains("names no server \"missing\"; it names bare, local, remote"),
            "{}",
            error("missing")
        );
    }

    #[test]
    fn variables_resolve_from_the_project_and_the_granted_environment() {
        let variables = Variables {
            root: Path::new("/work/notes"),
            granted: BTreeMap::from([("TOKEN".to_owned(), "t".to_owned())]),
        };
        assert_eq!(
            variables.resolve("${workspaceFolder}/server.mjs").unwrap(),
            "/work/notes/server.mjs"
        );
        assert_eq!(variables.resolve("${workspaceFolderBasename}").unwrap(), "notes");
        assert_eq!(variables.resolve("${env:TOKEN}-${TOKEN}-${PORT:-8080}").unwrap(), "t-t-8080");
        let error = |value| variables.resolve(value).unwrap_err().to_string();
        assert!(error("${input:token}").contains("can't be resolved without a person"));
        assert!(error("${HOME}").contains("grant HOME in the definition's execution.environment"));
        assert!(error("${HOME").contains("unclosed"));
    }

    #[test]
    fn a_relative_program_runs_from_its_directory() {
        let launch = Launch {
            program: "./bin/server".into(),
            arguments: vec!["--stdio".into()],
            directory: PathBuf::from("/work"),
            environment: BTreeMap::new(),
            named: Value::Null,
        };
        assert_eq!(
            launch.argv(),
            vec![
                Path::new("/work").join("./bin/server").to_string_lossy().into_owned(),
                "--stdio".into()
            ]
        );
        let named = Launch {
            program: "node".into(),
            ..launch
        };
        assert_eq!(named.argv()[0], "node");
    }
}
