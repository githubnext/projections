//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::{Command, MAX_COMMANDS, is_stable_id};
use anyhow::{Context as _, Result, ensure};
use projections_extractor_sdk::{array, text};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// The built-in's inputs: the commands to run (`inputs.commands`), the part [`crate::commands`] takes. The default names
/// none, so it's for a composition that runs none of its own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub commands: Vec<Command>,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    Ok(Options {
        commands: read_commands(&definition["inputs"])?,
    })
}

/// Reads `inputs.commands`: 1 to [`MAX_COMMANDS`] commands with distinct IDs, each read in order ([`Command::read`],
/// with a duplicate ID the error before the rest of its command). The first that isn't valid is the error.
pub fn read_commands(inputs: &Value) -> Result<Vec<Command>> {
    let commands = array(&inputs["commands"], "inputs.commands")?;
    command_count(commands.len())?;
    let mut seen = BTreeSet::new();
    commands
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let id = Command::read_id(value, index)?;
            ensure!(seen.insert(id), "Duplicate command-output command ID: {id}");
            Command::read(value, index)
        })
        .collect()
}

/// That `commands` are what `inputs.commands` must be, failing as [`read_commands`] does, through the same checks: 1
/// to [`MAX_COMMANDS`], with distinct stable IDs, each labelled and with a nonempty argv without NULs, checked in order.
pub(crate) fn check_commands(commands: &[Command]) -> Result<()> {
    command_count(commands.len())?;
    let mut seen = BTreeSet::new();
    for (index, command) in commands.iter().enumerate() {
        command_id(&json!(command.id), index)?;
        ensure!(
            seen.insert(command.id.as_str()),
            "Duplicate command-output command ID: {}",
            command.id
        );
        command_label(&json!(command.label))?;
        command_argv(&json!(command.argv))?;
    }
    Ok(())
}

/// That there are 1 to [`MAX_COMMANDS`] commands.
fn command_count(count: usize) -> Result<()> {
    ensure!(
        (1..=MAX_COMMANDS).contains(&count),
        "inputs.commands must contain 1–{MAX_COMMANDS} commands"
    );
    Ok(())
}

/// The ID of the command at `index`: a nonempty string without NULs, and a stable name.
pub(crate) fn command_id(id: &Value, index: usize) -> Result<&str> {
    let id = text(id, "command.id")?;
    ensure!(is_stable_id(id), "inputs.commands[{index}].id must be a stable name");
    Ok(id)
}

/// A command's label: a nonempty string without NULs.
pub(crate) fn command_label(label: &Value) -> Result<&str> {
    text(label, "command.label")
}

/// A command's argv: an array of nonempty strings without NULs, at least one.
pub(crate) fn command_argv(argv: &Value) -> Result<Vec<String>> {
    let argv = array(argv, "command.command")?
        .iter()
        .map(|argument| {
            argument
                .as_str()
                .filter(|argument| !argument.is_empty() && !argument.contains('\0'))
                .map(str::to_owned)
                .context("command must be a nonempty argv array without NULs")
        })
        .collect::<Result<Vec<_>>>()?;
    ensure!(!argv.is_empty(), "command must be a nonempty argv array without NULs");
    Ok(argv)
}
