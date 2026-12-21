//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] the helper's run and
//! a composition are made from: the only module that reads `inputs`, so nothing reads them while it runs. It also
//! gives the helper, which reads its inputs from its request, the inputs those options say ([`helper_request`]).

use crate::constants::{APPS_PROBLEM, DEFAULT_PYTHON};
use anyhow::{Context as _, Result, ensure};
use projections_extractor_sdk::{input, relative_path, text};
use serde_json::{Map, Value, json};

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
    /// `inputs.apps`: the labels of the apps whose models are kept; `None` keeps every installed app's.
    pub apps: Option<Vec<String>>,
    /// `inputs.database`: the alias of the database connection whose backend the models are read for; `None` is
    /// Django's `default`.
    pub database: Option<String>,
    /// `inputs.python`: the Python that runs the helper.
    pub python: String,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            snapshot: None,
            settings: None,
            root: None,
            apps: None,
            database: None,
            python: DEFAULT_PYTHON.to_owned(),
        }
    }
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: `inputs.env`
/// (which must not be set), `inputs.settings`, `inputs.root`, `inputs.apps`, `inputs.database`, then `inputs.python`.
/// With `inputs.snapshot` the others aren't read.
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
        apps: inputs.get("apps").map(apps).transpose()?,
        database: named("database")?,
        python: input(definition, "python", Some(DEFAULT_PYTHON))?.to_owned(),
    };
    check(&options)?;
    Ok(options)
}

/// That `options` are what their inputs must be: the settings module, the root, the database and the Python each a
/// nonempty string without NULs, the root a directory relative to the project and the apps a nonempty list of labels.
/// [`crate::read`] checks them so too, before it runs anything.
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
    if let Some(apps) = &options.apps {
        check_apps(apps)?;
    }
    if let Some(database) = &options.database {
        text(&json!(database), "inputs.database")?;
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

/// `inputs.apps` read: a nonempty list of app labels, as [`check_apps`] checks them.
fn apps(value: &Value) -> Result<Vec<String>> {
    let labels = value.as_array().context(APPS_PROBLEM)?;
    let labels = labels
        .iter()
        .map(|label| Ok(label.as_str().context(APPS_PROBLEM)?.to_owned()))
        .collect::<Result<Vec<_>>>()?;
    check_apps(&labels)?;
    Ok(labels)
}

/// That `apps` are what `inputs.apps` must be, as the helper checks them: a nonempty list of labels with text.
fn check_apps(apps: &[String]) -> Result<()> {
    ensure!(!apps.is_empty() && apps.iter().all(|label| !label.trim().is_empty()), APPS_PROBLEM);
    Ok(())
}

/// The request the helper is given: `request` with the inputs it reads (`inputs.settings`, `inputs.root`,
/// `inputs.apps` and `inputs.database`) as those `options` give them, and no others, so it runs with the options
/// checked, not the definition's.
pub(crate) fn helper_request(request: &Value, options: &Options) -> Value {
    let given = [
        ("settings", options.settings.as_ref().map(|settings| json!(settings))),
        ("root", options.root.as_ref().map(|root| json!(root))),
        ("apps", options.apps.as_ref().map(|apps| json!(apps))),
        ("database", options.database.as_ref().map(|database| json!(database))),
    ];
    let inputs: Map<String, Value> = given
        .into_iter()
        .filter_map(|(name, value)| Some((name.to_owned(), value?)))
        .collect();
    let mut request = request.clone();
    request["projection"]["definition"]["inputs"] = Value::Object(inputs);
    request
}
