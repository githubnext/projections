//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] the helper's run and
//! a composition are made from: the only module that reads `inputs`, so nothing reads them while it runs. It also
//! gives the helper, which reads its inputs from its request, the inputs those options say ([`helper_request`]).

use crate::constants::{APPS_PROBLEM, DEFAULT_PYTHON};
use anyhow::{Context as _, Result, anyhow};
use projections_extractor_sdk::{Diagnostic, fail, input, relative_path, text};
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
        let snapshot = input(definition, "snapshot", None).map_err(|error| invalid("snapshot", &error))?;
        return Ok(Options {
            snapshot: Some(snapshot.to_owned()),
            ..Options::default()
        });
    }
    if inputs.get("env").is_some() {
        return Err(fail(
            "inputs.env can't give the Django environment: name its variables in execution.environment instead",
            Some(Diagnostic::new(
                "Django environment values must come from the per-invocation source via execution.environment, never inputs.env",
            )),
        ));
    }
    let named = |name: &str| -> Result<Option<String>> {
        let Some(value) = inputs.get(name) else { return Ok(None) };
        let value = text(value, &format!("inputs.{name}")).map_err(|error| invalid(name, &error))?;
        Ok(Some(value.to_owned()))
    };
    let options = Options {
        snapshot: None,
        settings: named("settings")?,
        root: named("root")?,
        apps: inputs.get("apps").map(apps).transpose()?,
        database: named("database")?,
        python: input(definition, "python", Some(DEFAULT_PYTHON))
            .map_err(|error| invalid("python", &error))?
            .to_owned(),
    };
    check(&options)?;
    Ok(options)
}

/// That `options` are what their inputs must be: the settings module, the root, the database and the Python each a
/// nonempty string without NULs, the root a directory relative to the project and the apps a nonempty list of labels.
/// [`crate::read`] checks them so too, before it runs anything.
pub(crate) fn check(options: &Options) -> Result<()> {
    if let Some(snapshot) = &options.snapshot {
        text(&json!(snapshot), "inputs.snapshot").map_err(|error| invalid("snapshot", &error))?;
        return Ok(());
    }
    if let Some(settings) = &options.settings {
        text(&json!(settings), "inputs.settings").map_err(|error| invalid("settings", &error))?;
    }
    if let Some(root) = &options.root {
        check_root(root)?;
    }
    if let Some(apps) = &options.apps {
        check_apps(apps)?;
    }
    if let Some(database) = &options.database {
        text(&json!(database), "inputs.database").map_err(|error| invalid("database", &error))?;
    }
    text(&json!(options.python), "inputs.python").map_err(|error| invalid("python", &error))?;
    Ok(())
}

/// The failure of `inputs.<name>` that `error` says is invalid, saying what to set it to.
pub(crate) fn invalid(name: &str, error: &anyhow::Error) -> anyhow::Error {
    let summary = match name {
        "snapshot" => "inputs.snapshot isn't a file in the project: set it to the pre-exported schema's path",
        "settings" => "inputs.settings isn't a module's name: set it to the Django settings module, such as mysite.settings",
        "root" => "inputs.root isn't a directory in the project: set it to the directory the Django project's packages are imported from",
        "apps" => "inputs.apps isn't a list of app labels: set it to the labels of the installed apps to keep",
        "database" => "inputs.database isn't a database alias: set it to one the project's DATABASES names, such as default",
        _ => "inputs.python isn't an interpreter's name: set it to the Python with the project's dependencies, such as ./.venv/bin/python",
    };
    fail(summary, Some(Diagnostic::new(format!("{error:#}"))))
}

/// That `root` is what `inputs.root` must be: a nonempty string without NULs, relative to the project.
/// [`crate::settings_exist`] checks it so too.
pub(crate) fn check_root(root: &str) -> Result<()> {
    text(&json!(root), "inputs.root")
        .and_then(|root| relative_path(root).context("inputs.root must be a directory relative to the project"))
        .map_err(|error| invalid("root", &error))?;
    Ok(())
}

/// `inputs.apps` read: a nonempty list of app labels, as [`check_apps`] checks them.
fn apps(value: &Value) -> Result<Vec<String>> {
    let problem = || invalid("apps", &anyhow!(APPS_PROBLEM));
    let labels = value.as_array().ok_or_else(problem)?;
    let labels = labels
        .iter()
        .map(|label| Ok(label.as_str().ok_or_else(problem)?.to_owned()))
        .collect::<Result<Vec<_>>>()?;
    check_apps(&labels)?;
    Ok(labels)
}

/// That `apps` are what `inputs.apps` must be, as the helper checks them: a nonempty list of labels with text.
fn check_apps(apps: &[String]) -> Result<()> {
    if apps.is_empty() || apps.iter().any(|label| label.trim().is_empty()) {
        return Err(invalid("apps", &anyhow!(APPS_PROBLEM)));
    }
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
