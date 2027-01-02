//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] the files stage is
//! made with: the only module that reads `inputs`, so no stage reads them while it runs.

use crate::{DEFAULT_EXCLUDES, DEFAULT_TESTS, LanguageType, detect, failure, language};
use anyhow::{Result, anyhow};
use projections_extractor_sdk::{Diagnostic, array, fail, glob, globs, object, text};
use regex::Regex;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

/// The built-in's inputs, read from the definition: [`Options::read`] of its `inputs`.
pub fn options(definition: &Value) -> Result<Options> {
    Options::read(&definition["inputs"])
}

/// What the definition's inputs ask for, which the files stage takes ([`crate::files`]): which files to count, the
/// language of an extension, and which files are tests. The default is an empty definition's: [`DEFAULT_EXCLUDES`] left
/// out and [`DEFAULT_TESTS`] the tests.
#[derive(Debug, Clone)]
pub struct Options {
    /// `inputs.languages`: the language of each file extension, lowercased and without its leading `.`.
    pub languages: BTreeMap<String, LanguageType>,
    /// `inputs.include`: when any, only matching paths are counted.
    pub include: Vec<Regex>,
    /// `inputs.exclude`, and [`DEFAULT_EXCLUDES`] unless `inputs.defaultExcludes` is `false`.
    pub exclude: Vec<Regex>,
    /// `inputs.tests`, else [`DEFAULT_TESTS`]: a counted file matching any is a test.
    pub tests: Vec<Regex>,
}

impl Default for Options {
    fn default() -> Self {
        Options::read(&json!({})).expect("the default globs are valid")
    }
}

impl Options {
    /// Reads `inputs`, in order `languages`, `defaultExcludes`, `exclude`, `include` and `tests`; the first that isn't
    /// valid is the error.
    pub fn read(inputs: &Value) -> Result<Self> {
        let mut languages = BTreeMap::new();
        if let Some(value) = inputs.get("languages") {
            for (extension, name) in object(value, "inputs.languages").map_err(invalid_languages)? {
                let name = text(name, "inputs.languages value").map_err(invalid_languages)?;
                if !(extension.len() > 1 && extension.starts_with('.')) {
                    return Err(invalid_languages(anyhow!(
                        "inputs.languages keys must be file extensions beginning with \".\""
                    )));
                }
                let language = language(name, &format!("inputs.languages.{extension}")).map_err(|error| {
                    failure::failing(
                        "inputs.languages names a language tokei doesn't know: use one of tokei's language names, such as C++",
                        None,
                        error,
                    )
                })?;
                languages.insert(extension[1..].to_lowercase(), language);
            }
        }
        if let Some(defaults) = inputs.get("defaultExcludes")
            && !defaults.is_boolean()
        {
            return Err(fail(
                "inputs.defaultExcludes isn't a boolean: set it to true or false",
                Some(Diagnostic::new("inputs.defaultExcludes must be a boolean")),
            ));
        }
        let mut exclude = patterns(inputs.get("exclude"), "inputs.exclude")?;
        if inputs["defaultExcludes"] != false {
            for pattern in DEFAULT_EXCLUDES {
                exclude.push(glob(pattern)?);
            }
        }
        let include = patterns(inputs.get("include"), "inputs.include")?;
        let tests = match inputs.get("tests") {
            Some(value) => {
                array(value, "inputs.tests").map_err(|error| invalid_patterns("inputs.tests", error))?;
                patterns(Some(value), "inputs.tests")?
            }
            None => DEFAULT_TESTS.iter().map(|pattern| glob(pattern)).collect::<Result<_>>()?,
        };
        Ok(Options {
            languages,
            include,
            exclude,
            tests,
        })
    }

    /// Whether `path` is counted: it matches an include (when there are any) and no exclude.
    pub fn selects(&self, path: &str) -> bool {
        let included = self.include.is_empty() || self.include.iter().any(|pattern| pattern.is_match(path));
        included && !self.exclude.iter().any(|pattern| pattern.is_match(path))
    }

    /// The language of `path`: its extension's in `inputs.languages`, else tokei's ([`detect`]).
    pub fn language(&self, path: &str) -> Option<LanguageType> {
        let extension = Path::new(path)
            .extension()
            .map(|extension| extension.to_string_lossy().to_lowercase());
        extension
            .and_then(|extension| self.languages.get(&extension).copied())
            .or_else(|| detect(path))
    }

    /// Whether `path` is a test, by its path alone.
    pub fn is_test(&self, path: &str) -> bool {
        self.tests.iter().any(|pattern| pattern.is_match(path))
    }
}

/// The failure of an `inputs.languages` that isn't a map of file extensions to language names, for `error`.
fn invalid_languages(error: anyhow::Error) -> anyhow::Error {
    failure::failing(
        "inputs.languages isn't a map of file extensions to languages: key each language's name by its extension, such as .inc",
        None,
        error,
    )
}

/// The patterns the input `label` (`inputs.include`) lists, failing as the built-in does when it doesn't.
fn patterns(value: Option<&Value>, label: &str) -> Result<Vec<Regex>> {
    globs(value, label).map_err(|error| invalid_patterns(label, error))
}

/// The failure of the input `label` that isn't a list of path patterns, for `error`.
fn invalid_patterns(label: &str, error: anyhow::Error) -> anyhow::Error {
    failure::failing(
        &format!("{label} isn't a list of path patterns: set it to an array of globs, such as \"src/**\""),
        None,
        error,
    )
}

/// The definition's inputs, as a script's `pipeline(options, inputs)` receives them: `{}` when it has none.
#[cfg(feature = "scripts")]
pub(crate) fn script_inputs(definition: &Value) -> Value {
    match &definition["inputs"] {
        Value::Null => json!({}),
        inputs => inputs.clone(),
    }
}
