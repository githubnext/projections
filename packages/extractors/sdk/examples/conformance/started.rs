//! The started family's extractor and its driver (docs/contracts/extractors.md#conformance): an extractor that runs
//! tools with the SDK's tool runner, and the `started` it reports beside its document when the runner asks.
#![allow(
    clippy::disallowed_methods,
    reason = "the conformance driver starts the extractor it tests directly; extractors start theirs through Context::tool"
)]

use anyhow::{Context as _, Result};
use projections_extractor_sdk::{Context, contract, launch, serve};
use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, ExitCode, Stdio};

/// The started case's extractor, the case in `variable`.
pub(crate) fn extractor(variable: &str) -> ExitCode {
    let case: Value = serde_json::from_str(&std::env::var(variable).unwrap_or_default()).unwrap_or_default();
    serve(Context::read("conformance"), |cx| starting(cx, &case))
}

/// A started case, run as an extractor runs, through [`serve`], with the runner's variable when the case reports: its
/// exit status and the document it wrote.
pub(crate) fn answer(case: &Value, variable: &str) -> Result<Value> {
    let mut command = Command::new(std::env::current_exe()?);
    command
        .arg("--started")
        .env(variable, case.to_string())
        .env_remove(launch::REPORT_STARTED)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if case["report"].as_bool() == Some(true) {
        command.env(launch::REPORT_STARTED, "1");
    }
    let mut child = command.spawn()?;
    child
        .stdin
        .take()
        .context("no stdin")?
        .write_all(case["stdin"].to_string().as_bytes())?;
    let output = child.wait_with_output()?;
    let document: Value = serde_json::from_slice(&output.stdout).context("the extractor wrote no document")?;
    Ok(json!({"exit": output.status.code(), "document": document}))
}

/// A started case's extractor: it runs each tool with the tool runner, in the project's directory, with no
/// environment and no trust check, given its purpose when it has one, then writes an extraction with no items; the first
/// tool that fails fails it.
fn starting(cx: &Context, case: &Value) -> Result<Value> {
    for tool in case["tools"].as_array().into_iter().flatten() {
        let argv: Vec<String> = serde_json::from_value(tool["command"].clone())?;
        let (program, args) = argv.split_first().context("a tool has a program")?;
        let mut command = cx.tool(program).args(args.iter().cloned()).env_clear().skip_trust_check();
        if let Some(purpose) = tool["purpose"].as_str() {
            command = command.purpose(purpose);
        }
        command.run()?;
    }
    Ok(projections_extractor_sdk::extraction(
        contract::DEFAULT_SCHEMA,
        vec![],
        vec![],
        None,
    ))
}
