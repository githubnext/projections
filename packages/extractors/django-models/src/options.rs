//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] the helper's run and
//! a composition are made from: the only module that reads `inputs`, so nothing reads them while it runs.

use crate::constants::DEFAULT_PYTHON;
use anyhow::{Context as _, Result, ensure};
use projections_extractor_sdk::{input, relative_path, text};
use serde_json::{Value, json};

/// The built-in's inputs, which [`crate::read`] takes; none of the stages takes a part of them. The default loads the
/// settings module the environment names with `python3`, searched for anywhere in the revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// `inputs.snapshot`: a pre-exported schema, read in place of running Django.
    pub snapshot: Option<String>,
    /// `inputs.settings`: the Django settings module; `None` takes `DJANGO_SETTINGS_MODULE` from the environment.
    pub settings: Option<String>,
    /// `inputs.root` as written: the import root the settings module is under, relative to the project; `None` finds it
    /// anywhere.
    pub root: Option<String>,
    /// `inputs.python`: the Python that runs the helper.
    pub python: String,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            snapshot: None,
            settings: None,
            root: None,
            python: DEFAULT_PYTHON.to_owned(),
        }
    }
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: `inputs.env`
/// (which must not be set), `inputs.settings`, `inputs.root`, then `inputs.python`. With `inputs.snapshot` the others
/// aren't read.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    if inputs.get("snapshot").is_some() {
        return Ok(Options {
            snapshot: Some(input(definition, "snapshot", None)?.to_owned()),
            ..Options::default()
        });
    }
    ensure!(
        inputs.get("env").is_none(),
        "Django environment values must come from the per-invocation source via execution.environment, never inputs.env"
    );
    let named = |name: &str| -> Result<Option<String>> {
        let Some(value) = inputs.get(name) else { return Ok(None) };
        Ok(Some(text(value, &format!("inputs.{name}"))?.to_owned()))
    };
    let options = Options {
        snapshot: None,
        settings: named("settings")?,
        root: named("root")?,
        python: input(definition, "python", Some(DEFAULT_PYTHON))?.to_owned(),
    };
    check(&options)?;
    Ok(options)
}

/// That `options` are what their inputs must be: the settings module, the root and the Python each a nonempty string
/// without NULs, and the root a directory relative to the project. [`crate::read`] checks them so too, before it runs
/// anything.
pub(crate) fn check(options: &Options) -> Result<()> {
    if let Some(snapshot) = &options.snapshot {
        text(&json!(snapshot), "inputs.snapshot")?;
        return Ok(());
    }
    if let Some(settings) = &options.settings {
        text(&json!(settings), "inputs.settings")?;
    }
    if let Some(root) = &options.root {
        check_root(root)?;
    }
    text(&json!(options.python), "inputs.python")?;
    Ok(())
}

/// That `root` is what `inputs.root` must be: a nonempty string without NULs, relative to the project.
/// [`crate::settings_exist`] checks it so too.
pub(crate) fn check_root(root: &str) -> Result<()> {
    relative_path(text(&json!(root), "inputs.root")?).context("inputs.root must be a directory relative to the project")?;
    Ok(())
}
