//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, input, repository_path, strings, text};
use serde_json::{Value, json};

/// Where the index comes from: exactly one of `inputs.index` and `inputs.indexer`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// `inputs.index` as written: an index the revision holds.
    Index(String),
    /// `inputs.indexer`: the argv of the project's SCIP indexer, run at each revision with trust.
    Indexer(Vec<String>),
}

/// The built-in's inputs: the index stage takes the root and the source, the documents stage the root
/// ([`crate::index`], [`crate::documents`]). The default names no index, so the index stage fails, as a definition
/// that names none does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// `inputs.root` as written: where the indexer runs and the documents' paths start, relative to the repository;
    /// `"."` for its root.
    pub root: String,
    /// Where the index comes from.
    pub source: Option<Source>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            root: ".".to_owned(),
            source: None,
        }
    }
}

/// What a definition that names neither an index nor an indexer fails with.
pub(crate) const NO_SOURCE: &str = "Set inputs.indexer to the project's SCIP indexer (for example [\"scip-typescript\",\"index\",\"--output\",\"{output}\"]) or inputs.index to an existing index";

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: `inputs.root`,
/// then exactly one of `inputs.index` and `inputs.indexer`.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let root = input(definition, "root", Some("."))
        .map_err(|error| invalid_root(&error))?
        .to_owned();
    index_root(&root)?;
    let has = |name: &str| inputs.get(name).is_some_and(|value| !value.is_null());
    let source = match (has("indexer"), has("index")) {
        (true, true) => return Err(fail("Set inputs.indexer or inputs.index, not both", None)),
        (false, false) => return Err(no_source()),
        (false, true) => Source::Index(
            text(&inputs["index"], "inputs.index")
                .map_err(|error| invalid_index(&error))?
                .to_owned(),
        ),
        (true, false) => Source::Indexer(strings(&inputs["indexer"], "inputs.indexer").map_err(|error| invalid_indexer(&error))?),
    };
    check_source(&source)?;
    Ok(Options {
        root,
        source: Some(source),
    })
}

/// The directory `root` as a repository path (`""` for the repository's root), checked as `inputs.root` is. The index
/// and documents stages read it so.
pub(crate) fn index_root(root: &str) -> Result<String> {
    text(&json!(root), "inputs.root")
        .and_then(repository_path)
        .map_err(|error| invalid_root(&error))
}

/// The failure of a definition that names neither an index nor an indexer.
pub(crate) fn no_source() -> anyhow::Error {
    fail(NO_SOURCE, None)
}

/// The failure of an `inputs.root` that doesn't name a directory in the repository, for `error`.
fn invalid_root(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.root isn't a directory in the repository: set it to the project's directory, relative to the repository's root",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The failure of an `inputs.index` that isn't a file's path, for `error`.
fn invalid_index(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.index isn't a file's path: set it to the SCIP index's path, relative to the repository's root",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The failure of an `inputs.indexer` that isn't a command, for `error`.
fn invalid_indexer(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.indexer isn't a command: set it to the indexer's program and its arguments, one string each",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// That `source` is what its input must be: an index's path a nonempty string without NULs, an indexer's argv nonempty
/// strings without NULs, at least one. The index stage checks it so too.
pub(crate) fn check_source(source: &Source) -> Result<()> {
    match source {
        Source::Index(path) => text(&json!(path), "inputs.index")
            .map(|_| ())
            .map_err(|error| invalid_index(&error)),
        Source::Indexer(argv) => check_indexer(argv),
    }
}

/// That `argv` is what `inputs.indexer` must be: nonempty strings without NULs, at least one. [`crate::run_indexer`]
/// checks it so too.
pub(crate) fn check_indexer(argv: &[String]) -> Result<()> {
    for argument in argv {
        text(&json!(argument), "inputs.indexer").map_err(|error| invalid_indexer(&error))?;
    }
    if argv.is_empty() {
        return Err(invalid_indexer(&anyhow::anyhow!("inputs.indexer must be a nonempty argv")));
    }
    Ok(())
}

/// The definition's inputs as a Starlark script's `pipeline(options, inputs)` receives them (experimental): all of them,
/// the built-in's own and any the script reads for its own settings, untouched.
#[cfg(feature = "scripts")]
pub(crate) fn script_inputs(definition: &Value) -> Value {
    match &definition["inputs"] {
        Value::Null => json!({}),
        inputs => inputs.clone(),
    }
}

/// The [`Options`] a script's index stage factory is given, read and checked as the inputs of the same names are, so a
/// factory fails as the definition would: a `None` is left unset.
#[cfg(feature = "scripts")]
pub(crate) fn stage_options(given: &Value) -> Result<Options> {
    let inputs: serde_json::Map<String, Value> = given
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, value)| !value.is_null())
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    options(&json!({ "inputs": inputs }))
}
