//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, input, repository_path, strings, text};
use serde_json::{Value, json};

/// What a definition that names neither a what-if result nor a template fails with.
const NO_TEMPLATE: &str = "Set inputs.whatIfJsonPath to a saved what-if result, or inputs.templateFile to the template to run what-if for";

/// Where the what-if result comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WhatIf {
    /// `inputs.whatIfJsonPath` as written: a what-if result the revision holds, with the compiled template
    /// `inputs.templateJsonPath` names, if any.
    Json { what_if: String, template: Option<String> },
    /// What the Azure CLI predicts for a template, with trust.
    Native(Native),
}

/// The Azure CLI's what-if of a template: each field the input of the same name, as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Native {
    /// `inputs.azPath`, default `az`.
    pub az: String,
    /// `inputs.templateFile`: the Bicep or ARM template; `None` fails, as a definition that names none does.
    pub template_file: Option<String>,
    /// `inputs.scope`: `group` (the default), `sub`, `mg` or `tenant`.
    pub scope: String,
    /// `inputs.resourceGroup`, which the `group` scope requires.
    pub resource_group: Option<String>,
    /// `inputs.mode`, for the `group` scope.
    pub mode: Option<String>,
    /// `inputs.location`, which the `sub`, `tenant` and `mg` scopes require.
    pub location: Option<String>,
    /// `inputs.managementGroupId`, which the `mg` scope requires.
    pub management_group_id: Option<String>,
    /// `inputs.subscription`, for the `group` and `sub` scopes.
    pub subscription: Option<String>,
    /// `inputs.parameters`: repository-relative `.json` or `.bicepparam` files and `name=value` pairs.
    pub parameters: Vec<String>,
}

impl Default for Native {
    fn default() -> Self {
        Native {
            az: "az".to_owned(),
            template_file: None,
            scope: "group".to_owned(),
            resource_group: None,
            mode: None,
            location: None,
            management_group_id: None,
            subscription: None,
            parameters: vec![],
        }
    }
}

/// The built-in's inputs, the part [`crate::what_if`] takes. The default runs what-if for a template the definition
/// doesn't name, so the what-if stage fails, as a definition that names none does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    pub what_if: WhatIf,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            what_if: WhatIf::Native(Native::default()),
        }
    }
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: with
/// `inputs.whatIfJsonPath`, it and `inputs.templateJsonPath`; else `inputs.azPath`, `inputs.templateFile`,
/// `inputs.scope`, the options the scope requires or allows, then `inputs.parameters`.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let what_if = if inputs.get("whatIfJsonPath").is_some() {
        WhatIf::Json {
            what_if: named(definition, "whatIfJsonPath", None)?,
            template: match inputs.get("templateJsonPath") {
                Some(_) => Some(named(definition, "templateJsonPath", None)?),
                None => None,
            },
        }
    } else {
        WhatIf::Native(native(definition)?)
    };
    check(&what_if)?;
    Ok(Options { what_if })
}

/// The Azure CLI's what-if the definition names, each input read as the scope needs it.
fn native(definition: &Value) -> Result<Native> {
    let inputs = &definition["inputs"];
    let named = |name: &str| -> Result<Option<String>> {
        match inputs.get(name) {
            Some(_) => Ok(Some(self::named(definition, name, None)?)),
            None => Ok(None),
        }
    };
    let az = self::named(definition, "azPath", Some("az"))?;
    let template_file = Some(self::named(definition, "templateFile", None)?);
    let scope = self::named(definition, "scope", Some("group"))?;
    let mut native = Native {
        az,
        template_file,
        scope,
        ..Native::default()
    };
    match native.scope.as_str() {
        "group" => {
            native.resource_group = named("resourceGroup")?;
            native.mode = named("mode")?;
        }
        "sub" | "tenant" => native.location = named("location")?,
        "mg" => {
            native.management_group_id = named("managementGroupId")?;
            native.location = named("location")?;
        }
        _ => {}
    }
    if matches!(native.scope.as_str(), "group" | "sub") {
        native.subscription = named("subscription")?;
    }
    native.parameters = inputs
        .get("parameters")
        .map(|value| strings(value, "inputs.parameters"))
        .transpose()
        .map_err(|error| invalid("inputs.parameters", &error))?
        .unwrap_or_default();
    Ok(native)
}

/// That `what_if` is what its inputs must be: each path and value a nonempty string without NULs, the scope one of
/// `group`, `sub`, `mg` and `tenant` with the options it requires, and each parameter a repository-relative `.json` or
/// `.bicepparam` file or a `name=value` pair. The what-if stage and [`crate::native`] check it so too, before running
/// anything.
pub(crate) fn check(what_if: &WhatIf) -> Result<()> {
    match what_if {
        WhatIf::Json { what_if, template } => {
            nonempty(what_if, "inputs.whatIfJsonPath")?;
            if let Some(template) = template {
                nonempty(template, "inputs.templateJsonPath")?;
            }
            Ok(())
        }
        WhatIf::Native(native) => check_native(native),
    }
}

/// That the Azure CLI's what-if `native` is what its inputs must be ([`check`]).
pub(crate) fn check_native(native: &Native) -> Result<()> {
    nonempty(&native.az, "inputs.azPath")?;
    text(&json!(native.template_file), "inputs.templateFile").map_err(|error| invalid("inputs.templateFile", &error))?;
    nonempty(&native.scope, "inputs.scope")?;
    let scope = native.scope.as_str();
    let required = |value: &Option<String>, name: &str| -> Result<()> {
        match value {
            Some(value) => nonempty(value, &format!("inputs.{name}")),
            None => Err(fail(
                format!("inputs.{name} is required for the {scope} scope: set it, or choose another inputs.scope"),
                None,
            )),
        }
    };
    let optional = |value: &Option<String>, name: &str| -> Result<()> {
        value.as_deref().map_or(Ok(()), |value| nonempty(value, &format!("inputs.{name}")))
    };
    match scope {
        "group" => {
            required(&native.resource_group, "resourceGroup")?;
            optional(&native.mode, "mode")?;
        }
        "sub" | "tenant" => required(&native.location, "location")?,
        "mg" => {
            required(&native.management_group_id, "managementGroupId")?;
            required(&native.location, "location")?;
        }
        other => {
            return Err(invalid(
                "inputs.scope",
                &anyhow::anyhow!("inputs.scope must be group, sub, mg or tenant, not {other}"),
            ));
        }
    }
    if scope != "tenant" && scope != "mg" {
        optional(&native.subscription, "subscription")?;
    }
    for parameter in &native.parameters {
        nonempty(parameter, "inputs.parameters")?;
    }
    for parameter in &native.parameters {
        if parameter_file(parameter) {
            repository_path(parameter).map_err(|error| invalid("inputs.parameters", &error))?;
        } else if !parameter.contains('=') || parameter.starts_with('@') {
            return Err(invalid(
                "inputs.parameters",
                &anyhow::anyhow!("inputs.parameters entries are repository-relative .json/.bicepparam files or name=value pairs"),
            ));
        }
    }
    Ok(())
}

/// Whether the parameter `parameter` names a parameter file, by its extension.
pub(crate) fn parameter_file(parameter: &str) -> bool {
    [".json", ".bicepparam"].iter().any(|suffix| parameter.ends_with(suffix))
}

/// That `value` is what the input `label` must be: a nonempty string without NULs.
fn nonempty(value: &str, label: &str) -> Result<()> {
    text(&json!(value), label).map(|_| ()).map_err(|error| invalid(label, &error))
}

/// The input `inputs.<name>` as written, or `fallback` without it, failing as an invalid one does.
fn named(definition: &Value, name: &str, fallback: Option<&str>) -> Result<String> {
    input(definition, name, fallback)
        .map(str::to_owned)
        .map_err(|error| invalid(&format!("inputs.{name}"), &error))
}

/// The failure of the input `label` that isn't what it must be, for `error`.
pub(crate) fn invalid(label: &str, error: &anyhow::Error) -> anyhow::Error {
    let summary = match label {
        "inputs.whatIfJsonPath" => {
            "inputs.whatIfJsonPath isn't a file's path: set it to the saved what-if result's path, relative to the repository's root"
                .to_owned()
        }
        "inputs.templateJsonPath" => {
            "inputs.templateJsonPath isn't a file's path: set it to the compiled template's path, relative to the repository's root"
                .to_owned()
        }
        "inputs.templateFile" => NO_TEMPLATE.to_owned(),
        "inputs.azPath" => "inputs.azPath isn't a program: set it to the Azure CLI's executable, such as az".to_owned(),
        "inputs.scope" => "inputs.scope isn't a deployment scope: set it to group, sub, mg or tenant".to_owned(),
        "inputs.parameters" => {
            "inputs.parameters isn't a list of parameter files and name=value pairs: fix the entry the first error names".to_owned()
        }
        other => format!("{other} isn't a nonempty string: set it, or leave it out"),
    };
    fail(summary, Some(Diagnostic::new(format!("{error:#}"))))
}

/// The definition's inputs as a Starlark script's `pipeline(options, inputs)` receives them (experimental): all of them,
/// the built-in's own and any the script reads for its own settings, untouched.
#[cfg(feature = "scripts")]
pub(crate) fn script_inputs(definition: &Value) -> Value {
    match &definition["inputs"] {
        Value::Null => serde_json::json!({}),
        inputs => inputs.clone(),
    }
}

/// The [`Options`] a script's stage factory is given, read and checked as the inputs of the same names are, so a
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
    options(&serde_json::json!({ "inputs": inputs }))
}
