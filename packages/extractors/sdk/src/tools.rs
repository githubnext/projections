//! The tool runners an extractor calls for a tool's stdout: with the base environment and the definition's granted
//! variables, after checking trust ([`Context::run`] runs a tool exactly as given).

use crate::{Context, parse_json, tool_failure};
use anyhow::{Context as _, Result};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

/// Runs a tool with the base environment, the definition's granted variables and
/// `overrides`, after checking trust when `requires_trust`, and returns its stdout.
/// A failure's summary leads with `purpose`, as [`Context::run`]'s does.
pub fn execute(
    cx: &Context,
    cwd: &Path,
    argv: Vec<String>,
    stdin: Option<&str>,
    overrides: BTreeMap<String, String>,
    requires_trust: bool,
    purpose: Option<&str>,
) -> Result<String> {
    let tool = argv.first().cloned().unwrap_or_default();
    execute_reporting(cx, cwd, argv, stdin, overrides, requires_trust, purpose).map_err(|error| tool_failure(&tool, error))
}

/// [`execute`] without its generic tool-installation advice, for helpers whose own
/// error output already says what is missing.
pub fn execute_reporting(
    cx: &Context,
    cwd: &Path,
    argv: Vec<String>,
    stdin: Option<&str>,
    overrides: BTreeMap<String, String>,
    requires_trust: bool,
    purpose: Option<&str>,
) -> Result<String> {
    if requires_trust {
        cx.require_trust()?;
    }
    let mut environment = cx.environment(&cx.granted()?);
    environment.extend(overrides);
    Ok(cx.run(cwd, &argv, stdin, &environment, purpose)?.stdout)
}

/// [`execute`] for a tool that writes JSON, parsed by the Engine.
pub fn run(
    cx: &Context,
    cwd: &Path,
    argv: Vec<String>,
    stdin: Option<&str>,
    environment: BTreeMap<String, String>,
    purpose: Option<&str>,
) -> Result<Value> {
    let output = execute(cx, cwd, argv, stdin, environment, true, purpose)?;
    parse_json(&output).context("Extractor tool did not produce valid JSON")
}
