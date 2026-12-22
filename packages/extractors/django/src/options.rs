//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] the stages are made
//! with: the only module that reads `inputs`, so no stage reads them while it runs. The checks here are the ones the
//! stages make too, so a value given by hand is checked as its input is.

use crate::{Backend, DEFAULT_EXCLUDE, Globs, failure, fields, patterns};
use anyhow::{Context as _, Result, ensure};
use projections_extractor_sdk::{object, text};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The user model when `inputs.userModel` doesn't name one: Django's own.
pub const DEFAULT_USER_MODEL: &str = "auth.User";

/// The built-in's inputs: the files stage takes the apps and exclusions ([`crate::files`]), the migrations, state and
/// entities stages the swappable models ([`crate::migrations_stage`], [`crate::state_stage`], [`crate::entities`]), and
/// the entities stage the backend and the custom field classes too. The default reads every app outside test, fixture,
/// example and vendored directories, with PostgreSQL's column types and Django's user model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// `inputs.apps` as written (a single glob as a list of one): globs of the app directories to read; `None` reads
    /// every app.
    pub apps: Option<Vec<String>>,
    /// `inputs.exclude` as written (a single glob as a list of one): globs of the app directories left out; `None` is
    /// [`DEFAULT_EXCLUDE`].
    pub exclude: Option<Vec<String>>,
    /// `inputs.backend`: whose column types are shown.
    pub backend: Backend,
    /// `inputs.userModel` and `inputs.swappable`: the models swappable settings name.
    pub swappable: Swappable,
    /// `inputs.fields` as written: the Django field class each custom field class stands for.
    pub fields: BTreeMap<String, String>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            apps: None,
            exclude: None,
            backend: Backend::Postgresql,
            swappable: Swappable::default(),
            fields: BTreeMap::new(),
        }
    }
}

/// The models swappable settings name: `AUTH_USER_MODEL`'s is `user_model` unless `settings` names another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Swappable {
    /// `inputs.userModel`, as `app_label.ModelName`.
    pub user_model: String,
    /// `inputs.swappable`: other settings' models, each as `app_label.ModelName`.
    pub settings: BTreeMap<String, String>,
}

impl Default for Swappable {
    fn default() -> Self {
        Swappable {
            user_model: DEFAULT_USER_MODEL.to_owned(),
            settings: BTreeMap::new(),
        }
    }
}

impl Swappable {
    /// The model the swappable `setting` names.
    pub fn model(&self, setting: &str) -> Option<String> {
        match setting {
            "AUTH_USER_MODEL" => self.settings.get(setting).cloned().or_else(|| Some(self.user_model.clone())),
            _ => self.settings.get(setting).cloned(),
        }
    }
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: `inputs.backend`,
/// `inputs.userModel`, `inputs.swappable`, `inputs.fields`, `inputs.apps`, then `inputs.exclude`.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let backend = match inputs.get("backend") {
        Some(value) => text(value, "inputs.backend").and_then(Backend::parse).map_err(|error| {
            failure::failing(
                "inputs.backend isn't a backend this extractor knows: set it to postgresql, mysql or sqlite",
                None,
                error,
            )
        })?,
        None => Backend::Postgresql,
    };
    let user_model = match inputs.get("userModel") {
        Some(value) => {
            let model = text(value, "inputs.userModel").map_err(invalid_user_model)?;
            check_model(model, "inputs.userModel").map_err(invalid_user_model)?;
            model.to_owned()
        }
        None => DEFAULT_USER_MODEL.to_owned(),
    };
    let mut settings = BTreeMap::new();
    if let Some(value) = inputs.get("swappable") {
        for (setting, value) in object(value, "inputs.swappable").map_err(invalid_swappable)? {
            let label = format!("inputs.swappable.{setting}");
            let model = text(value, &label).map_err(invalid_swappable)?;
            check_model(model, &label).map_err(invalid_swappable)?;
            settings.insert(setting.clone(), model.to_owned());
        }
    }
    let mut written = BTreeMap::new();
    if let Some(value) = inputs.get("fields") {
        for (class, value) in object(value, "inputs.fields").map_err(invalid_fields)? {
            let django = text(value, &format!("inputs.fields.{class}")).map_err(invalid_fields)?;
            field_of(class, django).map_err(invalid_fields)?;
            written.insert(class.clone(), django.to_owned());
        }
    }
    let listed = |name: &str| -> Result<Option<Vec<String>>> {
        let label = format!("inputs.{name}");
        let Some(value) = inputs.get(name) else { return Ok(None) };
        let patterns = patterns(value, &label).map_err(|error| invalid_globs(&label, error))?;
        globs(&patterns, &label)?;
        Ok(Some(patterns))
    };
    let apps = listed("apps")?;
    let exclude = listed("exclude")?;
    Ok(Options {
        apps,
        exclude,
        backend,
        swappable: Swappable { user_model, settings },
        fields: written,
    })
}

/// That `model` is what the input `label` must name: a nonempty string without NULs, `app_label.ModelName`.
fn check_model(model: &str, label: &str) -> Result<()> {
    text(&json!(model), label)?;
    ensure!(
        model
            .split_once('.')
            .is_some_and(|(app, name)| !app.is_empty() && !name.is_empty() && !name.contains('.')),
        "{label} must name a model as app_label.ModelName, not {model}"
    );
    Ok(())
}

/// That `swappable`'s models are what `inputs.userModel`'s and `inputs.swappable`'s must be.
pub(crate) fn check_swappable(swappable: &Swappable) -> Result<()> {
    check_model(&swappable.user_model, "inputs.userModel").map_err(invalid_user_model)?;
    for (setting, model) in &swappable.settings {
        check_model(model, &format!("inputs.swappable.{setting}")).map_err(invalid_swappable)?;
    }
    Ok(())
}

/// The Django field class each custom field class in `fields` stands for, as `inputs.fields` names them: each a
/// nonempty string without NULs that is a Django field class.
pub(crate) fn fields_of(fields: &BTreeMap<String, String>) -> Result<BTreeMap<String, &'static str>> {
    fields
        .iter()
        .map(|(class, django)| Ok((class.clone(), field_of(class, django).map_err(invalid_fields)?)))
        .collect()
}

/// The Django field class the custom field class `class` stands for, `django` as `inputs.fields` names it.
fn field_of(class: &str, django: &str) -> Result<&'static str> {
    let label = format!("inputs.fields.{class}");
    text(&json!(django), &label)?;
    fields::known(django).with_context(|| format!("{label} must be a Django field class, such as ForeignKey, not {django}"))
}

/// The globs `patterns` name, as the input `label`'s are read: each a nonempty string without NULs.
pub(crate) fn globs(patterns: &[String], label: &str) -> Result<Globs> {
    let checked = || {
        for pattern in patterns {
            text(&json!(pattern), label)?;
        }
        Globs::new(patterns)
    };
    checked().map_err(|error| invalid_globs(label, error))
}

/// The app directories `exclude` leaves out ([`Options::exclude`]), [`DEFAULT_EXCLUDE`] without it.
pub(crate) fn exclusions(exclude: Option<&[String]>) -> Result<Globs> {
    match exclude {
        Some(patterns) => globs(patterns, "inputs.exclude"),
        None => Globs::new(&DEFAULT_EXCLUDE.map(str::to_owned)),
    }
}

/// The failure of an `inputs.userModel` that doesn't name a model, for `error`.
fn invalid_user_model(error: anyhow::Error) -> anyhow::Error {
    failure::failing(
        "inputs.userModel doesn't name a model: set it to app_label.ModelName, such as accounts.User",
        None,
        error,
    )
}

/// The failure of an `inputs.swappable` that doesn't map settings to models, for `error`.
fn invalid_swappable(error: anyhow::Error) -> anyhow::Error {
    failure::failing(
        "inputs.swappable doesn't map settings to models: set each setting to app_label.ModelName",
        None,
        error,
    )
}

/// The failure of an `inputs.fields` that doesn't map custom field classes to Django's, for `error`.
fn invalid_fields(error: anyhow::Error) -> anyhow::Error {
    failure::failing(
        "inputs.fields doesn't map field classes to Django's: set each to a Django field class, such as DecimalField",
        None,
        error,
    )
}

/// The failure of the input `label` (`inputs.apps` or `inputs.exclude`) that isn't a list of app directory globs, for
/// `error`.
fn invalid_globs(label: &str, error: anyhow::Error) -> anyhow::Error {
    failure::failing(
        &format!("{label} isn't a list of app directory globs: set it to a glob, or an array of them"),
        None,
        error,
    )
}
