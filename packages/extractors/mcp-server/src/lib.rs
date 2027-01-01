//! MCP server: the tools, resources, resource templates and prompts a Model Context Protocol server lists, read by
//! starting it over stdio as the repository configures it, as `api/v0` declarations.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md): everything it extracts is the public
//! `projections-extractor-mcp` library, and its extraction is that library's default composition,
//! `extract(cx, defaults)`, as a custom extractor that composes its own conventions on top runs it. This crate only
//! describes it.

use anyhow::Result;
use projections_extractor_mcp::{defaults, extract};
use projections_extractor_sdk::{Access, Context, Descriptor, Determinism, Program, Trust};
use serde_json::{Value, json};

pub const ID: &str = "mcp-server";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "MCP server",
        description: "The tools, resources, resource templates and prompts a Model Context Protocol server lists, with each definition's estimated tokens, read by starting the server over stdio as the repository configures it",
        schema: "api/v0",
        renderer: "api",
        trust: Trust::WhenExecutingTools,
        access: Access::Checkout,
        determinism: Determinism::Environmental,
        inputs: json!({
            "configuration": "The stdio server an MCP client configuration in the project starts, as {file, server}: .vscode/mcp.json, .mcp.json or .cursor/mcp.json and the server's name there (requires --trust)",
            "command": "Instead of a configuration, the server's argv, run without a shell (requires --trust)",
            "directory": "Where inputs.command runs, relative to the project; default the project's root",
        }),
        template_inputs: Some(json!({"configuration": {"file": ".vscode/mcp.json", "server": "my-server"}})),
        template_execution: None,
        // Explore keeps a project that depends on an MCP SDK or publishes a server manifest, and has a stdio entry point
        // that runs the repository's own code.
        detects: &[
            ".vscode/mcp.json",
            ".mcp.json",
            ".cursor/mcp.json",
            "**/package.json",
            "**/pyproject.toml",
            "**/requirements*.txt",
            "**/go.mod",
            "**/Cargo.toml",
            "**/*.csproj",
            "**/pom.xml",
            "**/build.gradle",
            "**/build.gradle.kts",
            "**/server.json",
        ],
    }
}

/// It always starts the server, which is the repository's own code.
pub fn requires_trust(_inputs: &Value) -> bool {
    true
}

/// The files whose changes may change what it shows: any, since the server may read anything.
pub fn relevance(_inputs: &Value) -> Vec<String> {
    Vec::new()
}

/// The programs this extractor runs with `inputs`, which `projections doctor` and `explore` check are installed: the
/// program `inputs.command` names. A configuration's is read from the revision when it runs.
pub fn programs(inputs: &Value) -> Vec<Program> {
    let Some(program) = inputs["command"].get(0).and_then(Value::as_str) else {
        return Vec::new();
    };
    let mut program = Program::fixed(program, "install it, as the project's own tooling does");
    if let Some(directory) = inputs["directory"].as_str() {
        program.directory = Some(directory.to_owned());
    }
    vec![program]
}

/// The default pipeline of the `mcp` library's stages.
pub fn collect(cx: &Context) -> Result<Value> {
    extract(cx, defaults)
}

/// The module a Starlark script loads to compose the built-in (experimental).
pub use projections_extractor_mcp::script::SCRIPT_MODULE;

/// The pipeline `script` composes from the `mcp` library's stages, and its own (experimental).
pub fn collect_script(cx: &Context, script: &projections_extractor_mcp::script::Script) -> Result<Value> {
    projections_extractor_mcp::script::collect_script(cx, script)
}
