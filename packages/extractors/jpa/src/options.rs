//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is made
//! from: the only module that reads `inputs`, so no stage reads them while it runs.

use crate::Naming;
use anyhow::{Result, ensure};
use projections_extractor_sdk::{globs, input, strings, text};
use serde_json::{Value, json};
use std::fmt;

/// What `inputs.sources` and each of its selections are called in messages.
const SOURCES: &str = "JPA sources";
/// What `inputs.exclude` and each of its globs are called in messages.
const EXCLUDE: &str = "JPA exclude";

/// The built-in's inputs: the files stage takes the selections and exclusions ([`crate::files`]), the schema stage the
/// naming ([`crate::schema_stage`]); with a snapshot, [`crate::extract`] reads the pre-exported schema instead. The
/// default discovers every source outside test sources and keeps JPA's names.
#[derive(Clone)]
pub struct Options {
    /// `inputs.snapshot`: a pre-exported schema, read in place of the sources.
    pub snapshot: Option<String>,
    /// `inputs.sources` as written (a single string is a list of one): the files, folders or globs to scan; `None`
    /// discovers every `.java` and `.kt` file outside test sources.
    pub sources: Option<Vec<String>>,
    /// `inputs.exclude`: globs of sources to leave out.
    pub exclude: Vec<String>,
    /// `inputs.naming`'s physical naming strategy.
    pub naming: Naming,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            snapshot: None,
            sources: None,
            exclude: Vec::new(),
            naming: Naming::jpa(),
        }
    }
}

impl fmt::Debug for Options {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Options")
            .field("snapshot", &self.snapshot)
            .field("sources", &self.sources)
            .field("exclude", &self.exclude)
            .field("naming", &self.naming.name())
            .finish()
    }
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: `inputs.naming`,
/// `inputs.exclude`, then `inputs.sources`. With `inputs.snapshot` the others aren't read.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    if inputs.get("snapshot").is_some() {
        return Ok(Options {
            snapshot: Some(input(definition, "snapshot", None)?.to_owned()),
            ..Options::default()
        });
    }
    let naming = Naming::from_input(inputs.get("naming"))?;
    let exclude = match inputs.get("exclude") {
        Some(value) => strings(value, EXCLUDE)?,
        None => Vec::new(),
    };
    let _globs = check_exclude(&exclude)?;
    let sources = match inputs.get("sources") {
        Some(Value::String(selection)) => Some(vec![selection.clone()]),
        Some(value) => Some(strings(value, SOURCES)?),
        None => None,
    };
    if let Some(sources) = &sources {
        check_sources(sources)?;
    }
    Ok(Options {
        snapshot: None,
        sources,
        exclude,
        naming,
    })
}

/// That `exclude` are what `inputs.exclude` must be, each a nonempty string without NULs that is a glob: whether a
/// source is one they leave out. [`crate::select`] and the files stage check them so too.
pub(crate) fn check_exclude(exclude: &[String]) -> Result<impl Fn(&str) -> bool + use<>> {
    let patterns = globs(Some(&json!(exclude)), EXCLUDE)?;
    Ok(move |file: &str| patterns.iter().any(|pattern| pattern.is_match(file)))
}

/// That `sources` are what `inputs.sources` must be: at least one selection, each a nonempty string without NULs.
/// [`crate::select`] and the files stage check them so too.
pub(crate) fn check_sources(sources: &[String]) -> Result<()> {
    for selection in sources {
        text(&json!(selection), SOURCES)?;
    }
    ensure!(!sources.is_empty(), "inputs.sources must name at least one file, folder or glob");
    Ok(())
}
