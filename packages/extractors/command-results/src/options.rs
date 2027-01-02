//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::failure::failing;
use crate::{Command, MAX_COMMANDS, Presentation, is_stable_id};
use anyhow::{Context as _, Result, anyhow, ensure};
use projections_extractor_sdk::{Diagnostic, array, fail, object, text};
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
    let commands = array(&inputs["commands"], "inputs.commands").map_err(|error| {
        failing(
            "inputs.commands isn't a list of commands: set it to an array of them, each with an id, a label and a command",
            None,
            error,
        )
    })?;
    command_count(commands.len())?;
    let mut seen = BTreeSet::new();
    commands
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let id = Command::read_id(value, index)?;
            if !seen.insert(id) {
                return Err(duplicate(id));
            }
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
        if !seen.insert(command.id.as_str()) {
            return Err(duplicate(&command.id));
        }
        command_label(&json!(command.label), index)?;
        command_argv(&json!(command.argv), index)?;
    }
    Ok(())
}

/// That there are 1 to [`MAX_COMMANDS`] commands.
fn command_count(count: usize) -> Result<()> {
    if !(1..=MAX_COMMANDS).contains(&count) {
        return Err(fail(
            format!("inputs.commands lists no commands, or more than {MAX_COMMANDS}: list 1 to {MAX_COMMANDS}"),
            Some(Diagnostic::new(format!("inputs.commands must contain 1–{MAX_COMMANDS} commands"))),
        ));
    }
    Ok(())
}

/// The failure of a second command with the ID `id`.
fn duplicate(id: &str) -> anyhow::Error {
    fail(
        "Two commands in inputs.commands have one id: give each its own",
        Some(Diagnostic::new(format!("Duplicate command-output command ID: {id}"))),
    )
}

/// The command at `index`: an object.
pub(crate) fn command_object(value: &Value, index: usize) -> Result<()> {
    object(value, &format!("inputs.commands[{index}]")).map_err(|error| {
        failing(
            &format!("inputs.commands[{index}] isn't a command: set it to an object with an id, a label and a command"),
            None,
            error,
        )
    })?;
    Ok(())
}

/// The ID of the command at `index`: a nonempty string without NULs, and a stable name.
pub(crate) fn command_id(id: &Value, index: usize) -> Result<&str> {
    let invalid = |error| {
        failing(
            &format!(
                "inputs.commands[{index}].id isn't a stable name: use up to 100 letters, digits, dots, underscores and dashes, starting with a letter or digit"
            ),
            None,
            error,
        )
    };
    let id = text(id, "command.id").map_err(invalid)?;
    if !is_stable_id(id) {
        return Err(invalid(anyhow!("inputs.commands[{index}].id must be a stable name")));
    }
    Ok(id)
}

/// The label of the command at `index`: a nonempty string without NULs.
pub(crate) fn command_label(label: &Value, index: usize) -> Result<&str> {
    text(label, "command.label").map_err(|error| {
        failing(
            &format!("inputs.commands[{index}].label isn't set: set it to the title its output is shown under"),
            None,
            error,
        )
    })
}

/// The presentation the command at `index` names: prose or formatted.
pub(crate) fn command_presentation(name: &Value, index: usize) -> Result<Presentation> {
    name.as_str()
        .context("command.presentation must be prose or formatted")
        .and_then(|name| {
            Presentation::parse(name).with_context(|| format!("inputs.commands[{index}].presentation must be prose or formatted"))
        })
        .map_err(|error| {
            failing(
                &format!("inputs.commands[{index}].presentation isn't prose or formatted: set it to one of them, or leave it out"),
                None,
                error,
            )
        })
}

/// The argv of the command at `index`: an array of nonempty strings without NULs, at least one.
pub(crate) fn command_argv(argv: &Value, index: usize) -> Result<Vec<String>> {
    argv_of(argv).map_err(|error| {
        failing(
            &format!(
                "inputs.commands[{index}].command isn't a program and its arguments: set it to an array of them, such as [\"node\", \"--version\"]"
            ),
            None,
            error,
        )
    })
}

/// `argv`, an array of nonempty strings without NULs, at least one.
fn argv_of(argv: &Value) -> Result<Vec<String>> {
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

/// The definition's inputs, as a script's `pipeline(options, inputs)` receives them: `{}` when it has none.
#[cfg(feature = "scripts")]
pub(crate) fn script_inputs(definition: &Value) -> Value {
    match &definition["inputs"] {
        Value::Null => json!({}),
        inputs => inputs.clone(),
    }
}
