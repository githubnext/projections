//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] the stages are made
//! with: the only module that reads `inputs`, so no stage reads them while it runs.

use crate::{DEFAULT_MAX_ENTITIES, failure, in_git_directory};
use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, globs};
use regex::Regex;
use serde_json::Value;

/// The built-in's inputs and entity limit, read from the definition: [`Options::read`].
pub fn options(definition: &Value) -> Result<Options> {
    Options::read(definition)
}

/// Whether `path` is mapped by the globs `include` and `exclude`: it isn't in a [`crate::GIT_DIRECTORY`], matches an
/// include (when there are any) and no exclude.
pub fn selects(include: &[Regex], exclude: &[Regex], path: &str) -> bool {
    let included = include.is_empty() || include.iter().any(|pattern| pattern.is_match(path));
    !in_git_directory(path) && included && !exclude.iter().any(|pattern| pattern.is_match(path))
}

/// What the definition's inputs ask for, which the stages are made with: which files to map ([`crate::files`]), whether
/// to count their lines ([`crate::lines`]), and the entity limit ([`crate::lines`], [`crate::tree`]).
#[derive(Debug, Clone)]
pub struct Options {
    /// `inputs.include`: when any, only matching paths are mapped.
    pub include: Vec<Regex>,
    /// `inputs.exclude`: matching paths aren't mapped.
    pub exclude: Vec<Regex>,
    /// `inputs.lines`: also count the lines of each text file.
    pub lines: bool,
    /// The definition's entity limit, `execution.maxEntities`, else [`DEFAULT_MAX_ENTITIES`].
    pub limit: usize,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            include: vec![],
            exclude: vec![],
            lines: false,
            limit: DEFAULT_MAX_ENTITIES,
        }
    }
}

impl Options {
    /// Reads `definition`'s inputs, in order `include`, `exclude` and `lines` (the first that isn't valid is the error),
    /// and its entity limit.
    pub fn read(definition: &Value) -> Result<Self> {
        let inputs = &definition["inputs"];
        let include = patterns(inputs.get("include"), "inputs.include")?;
        let exclude = patterns(inputs.get("exclude"), "inputs.exclude")?;
        let lines = match inputs.get("lines") {
            None | Some(Value::Null) => false,
            Some(Value::Bool(value)) => *value,
            Some(_) => {
                return Err(fail(
                    "inputs.lines isn't a boolean: set it to true or false",
                    Some(Diagnostic::new("inputs.lines must be a boolean")),
                ));
            }
        };
        let limit = definition["execution"]["maxEntities"]
            .as_u64()
            .map_or(DEFAULT_MAX_ENTITIES, |limit| limit as usize);
        Ok(Options {
            include,
            exclude,
            lines,
            limit,
        })
    }

    /// Whether `path` is mapped: it isn't in a [`crate::GIT_DIRECTORY`], matches an include (when there are any) and no
    /// exclude ([`selects`]).
    pub fn selects(&self, path: &str) -> bool {
        selects(&self.include, &self.exclude, path)
    }
}

/// The patterns the input `label` (`inputs.include`) lists, failing as the built-in does when it doesn't.
fn patterns(value: Option<&Value>, label: &str) -> Result<Vec<Regex>> {
    globs(value, label).map_err(|error| {
        failure::failing(
            &format!("{label} isn't a list of path patterns: set it to an array of globs, such as \"src/**\""),
            None,
            error,
        )
    })
}

/// The definition's inputs, as a script's `pipeline(options, inputs)` receives them: `{}` when it has none.
#[cfg(feature = "scripts")]
pub(crate) fn script_inputs(definition: &Value) -> Value {
    match &definition["inputs"] {
        Value::Null => serde_json::json!({}),
        inputs => inputs.clone(),
    }
}
