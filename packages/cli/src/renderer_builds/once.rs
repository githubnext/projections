//! Building a renderer once, for a command that draws without the service (`image`, `--html`, `check`): its package's
//! `build.command` runs when its output is missing or older than its sources, and the command waits for it.

use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
    time::{Instant, SystemTime},
};

use serde_json::Value;

use super::{
    constants::{COMMAND_TIMEOUT, MAX_SCANNED_ENTRIES, ONCE_OUTPUT_BYTES, ONCE_REPORTED_LINES},
    plan_sources, renderer_plan,
    run::command_environment,
    sources::{Plan, scan},
};
use crate::supervision::Group;

/// Whether a renderer's output is there and no source is newer than it. A scan that couldn't see every source never
/// says so.
pub fn current(root: &Path, definition: &Value, plan: &Plan) -> bool {
    let Some(built) = modified(&root.join(&plan.output)) else {
        return false;
    };
    let sources = scan(
        root,
        &plan_sources(definition, plan),
        std::slice::from_ref(&plan.output),
        MAX_SCANNED_ENTRIES,
    );
    sources.complete() && sources.newest <= Some(built)
}

fn modified(output: &Path) -> Option<SystemTime> {
    std::fs::metadata(output.join("index.html"))
        .and_then(|metadata| metadata.modified())
        .ok()
}

/// Builds a definition's custom renderer in the working tree at `root` with its package's `build.command`, unless its
/// output is current. Only a package that declares `build` builds; anything else is left as it is. It runs the team's
/// code, so the caller must have trust. An error says why it didn't build, with the end of the command's output.
pub fn build_once(root: &Path, definition: &Value) -> Result<(), String> {
    let Some(plan) = renderer_plan(root, definition).filter(|plan| plan.command.is_some()) else {
        return Ok(());
    };
    if current(root, definition, &plan) {
        return Ok(());
    }
    run(root, definition, &plan)?;
    if modified(&root.join(&plan.output)).is_none() {
        return Err(format!(
            "`{}` succeeded but wrote no {}/index.html: build.output names the directory it writes",
            plan.display("build"),
            plan.output
        ));
    }
    Ok(())
}

fn run(root: &Path, definition: &Value, plan: &Plan) -> Result<(), String> {
    let argv = plan.command.as_deref().unwrap_or_default();
    let shown = plan.display("build");
    let mut command = Command::new(&argv[0]);
    command
        .args(&argv[1..])
        .current_dir(root.join(&plan.package))
        .env_clear()
        .envs(command_environment(definition))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut group = Group::new().map_err(|error| format!("`{shown}` didn't start: {error:#}"))?;
    group.prepare(&mut command);
    let mut child = command.spawn().map_err(|error| format!("`{shown}` didn't start: {error}"))?;
    group
        .adopt(&mut child)
        .map_err(|error| format!("`{shown}` didn't start: {error:#}"))?;
    let readers = [
        child.stdout.take().map(|out| Box::new(out) as Box<dyn Read + Send>),
        child.stderr.take().map(|err| Box::new(err) as Box<dyn Read + Send>),
    ];
    let threads: Vec<_> = readers
        .into_iter()
        .flatten()
        .map(|reader| std::thread::spawn(move || keep_start(reader)))
        .collect();
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if start.elapsed() > COMMAND_TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
            Err(error) => return Err(format!("`{shown}` failed: {error}")),
        }
    };
    drop(group);
    let output: String = threads
        .into_iter()
        .filter_map(|thread| thread.join().ok())
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .collect::<Vec<_>>()
        .join("\n");
    match status {
        Some(status) if status.success() => Ok(()),
        Some(status) => Err(format!(
            "`{shown}` exited with {}{}",
            status.code().map_or("a signal".to_owned(), |code| code.to_string()),
            excerpt(&output)
        )),
        None => Err(format!(
            "`{shown}` was stopped after {} seconds{}",
            COMMAND_TIMEOUT.as_secs(),
            excerpt(&output)
        )),
    }
}

/// The start of what a pipe carries, read to its end so the command never waits on it.
fn keep_start(mut reader: Box<dyn Read + Send>) -> Vec<u8> {
    let mut kept = Vec::new();
    let mut buffer = [0; 8192];
    while let Ok(count) = reader.read(&mut buffer) {
        if count == 0 {
            break;
        }
        let room = ONCE_OUTPUT_BYTES.saturating_sub(kept.len()).min(count);
        kept.extend_from_slice(&buffer[..room]);
    }
    kept
}

/// The first lines of a command's output that say something, after a colon; empty when it said nothing.
fn excerpt(output: &str) -> String {
    let lines: Vec<&str> = output
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.trim().is_empty())
        .take(ONCE_REPORTED_LINES)
        .collect();
    if lines.is_empty() {
        String::new()
    } else {
        format!(":\n{}", lines.join("\n"))
    }
}
