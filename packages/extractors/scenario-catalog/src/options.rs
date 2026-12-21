//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] the files stage is
//! made with: the only module that reads `inputs`, so no stage reads them while it runs.

use crate::DEFAULT_INCLUDE;
use anyhow::Result;
use projections_extractor_sdk::{glob, globs};
use regex::Regex;
use serde_json::{Value, json};

/// The built-in's inputs, read from the definition: [`Options::read`] of its `inputs`.
pub fn options(definition: &Value) -> Result<Options> {
    Options::read(&definition["inputs"])
}

/// What the definition's inputs ask for, which the files stage takes ([`crate::files`]): which documents to read. The
/// default is an empty definition's: [`DEFAULT_INCLUDE`].
#[derive(Debug, Clone)]
pub struct Options {
    /// `inputs.include`, else [`DEFAULT_INCLUDE`]: only matching paths are read.
    pub include: Vec<Regex>,
    /// `inputs.exclude`: matching paths are left out.
    pub exclude: Vec<Regex>,
}

impl Default for Options {
    fn default() -> Self {
        Options::read(&json!({})).expect("the default include is a valid glob")
    }
}

impl Options {
    /// Reads `inputs`, in order `include` and `exclude`; the first that isn't valid is the error.
    pub fn read(inputs: &Value) -> Result<Self> {
        let mut include = globs(inputs.get("include"), "inputs.include")?;
        if include.is_empty() {
            include.push(glob(DEFAULT_INCLUDE)?);
        }
        let exclude = globs(inputs.get("exclude"), "inputs.exclude")?;
        Ok(Options { include, exclude })
    }

    /// Whether `path` is read: it matches an include and no exclude.
    pub fn selects(&self, path: &str) -> bool {
        let matches = |patterns: &[Regex]| patterns.iter().any(|pattern| pattern.is_match(path));
        matches(&self.include) && !matches(&self.exclude)
    }
}
