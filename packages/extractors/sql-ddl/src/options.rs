//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::{Dialect, Layout};
use anyhow::{Result, bail, ensure};
use projections_extractor_sdk::{glob, strings, text};
use serde_json::{Value, json};

/// The built-in's inputs: the files stage takes the schema, the migrations and the layout, the dialect stage the
/// dialect, the apply stage the exclusions and the types stage the types ([`crate::files`], [`crate::dialect_stage`],
/// [`crate::apply_stage`], [`crate::types_stage`]). The default discovers the files, their layout and their dialect.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.schema` (a single path as a list of one), as written: the schema files or globs, at least one.
    pub schema: Option<Vec<String>>,
    /// `inputs.migrations` (a single directory as a list of one), as written: the migration directories, at least one.
    pub migrations: Option<Vec<String>>,
    /// `inputs.layout`: how the migrations are ordered; `None` shows it from their files.
    pub layout: Option<Layout>,
    /// `inputs.dialect`; `None` keeps one already chosen, else shows it from the files' syntax.
    pub dialect: Option<Dialect>,
    /// `inputs.exclude` as written: the globs of the tables left out.
    pub exclude: Vec<String>,
    /// `inputs.types`: type names the database has besides the dialect's and those the files declare.
    pub types: Vec<String>,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: the exclusions,
/// the layout, the schema, the migrations, the dialect, then the types.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let exclude = inputs
        .get("exclude")
        .map(|exclude| strings(exclude, "inputs.exclude"))
        .transpose()?
        .unwrap_or_default();
    let _ = exclusions(&exclude)?;
    let listed = |name: &str| -> Result<Option<Vec<String>>> {
        let label = format!("inputs.{name}");
        let Some(value) = inputs.get(name) else { return Ok(None) };
        let paths = match value {
            Value::String(path) => vec![path.clone()],
            other => strings(other, &label)?,
        };
        check_paths(&paths, &label)?;
        Ok(Some(paths))
    };
    let layout = match inputs.get("layout") {
        Some(name) => Some(layout(text(name, "inputs.layout")?)?),
        None => None,
    };
    let schema = listed("schema")?;
    let migrations = listed("migrations")?;
    let dialect = match inputs.get("dialect") {
        Some(name) => Some(dialect(text(name, "inputs.dialect")?)?),
        None => None,
    };
    let types = inputs
        .get("types")
        .map(|types| strings(types, "inputs.types"))
        .transpose()?
        .unwrap_or_default();
    Ok(Options {
        schema,
        migrations,
        layout,
        dialect,
        exclude,
        types,
    })
}

/// The layout `name` names, as `inputs.layout` does.
fn layout(name: &str) -> Result<Layout> {
    let names: Vec<&str> = Layout::ALL.iter().map(|layout| layout.name()).collect();
    let Some(layout) = Layout::named(name) else {
        bail!("inputs.layout is {name}; it can be {}", names.join(", "));
    };
    Ok(layout)
}

/// The dialect `name` names, as `inputs.dialect` does.
fn dialect(name: &str) -> Result<Dialect> {
    let Some(dialect) = Dialect::named(name) else {
        bail!("inputs.dialect is {name}; it can be postgresql, mysql, sqlite, sqlserver or oracle");
    };
    Ok(dialect)
}

/// The paths `paths` name, each a nonempty string without NULs, at least one, as the input `label`'s must (a single
/// path as a list of one), each as a path relative to the project. The files stage reads them so.
pub(crate) fn check_paths(paths: &[String], label: &str) -> Result<Vec<String>> {
    for path in paths {
        text(&json!(path), label)?;
    }
    ensure!(!paths.is_empty(), "{label} must name at least one path");
    paths.iter().map(|path| crate::files::join("", path)).collect()
}

/// Whether a table is one of those the globs `exclude` names, each a nonempty string without NULs, as
/// `inputs.exclude`'s must be. The apply stage reads them so.
pub(crate) fn exclusions(exclude: &[String]) -> Result<impl Fn(&str) -> bool + 'static> {
    for pattern in exclude {
        text(&json!(pattern), "inputs.exclude")?;
    }
    let patterns = exclude.iter().map(|pattern| glob(pattern)).collect::<Result<Vec<_>>>()?;
    Ok(move |table: &str| patterns.iter().any(|pattern| pattern.is_match(table)))
}

/// That each of `types` is a nonempty string without NULs, as `inputs.types`' must be. The types stage checks them so.
pub(crate) fn check_types(types: &[String]) -> Result<()> {
    for name in types {
        text(&json!(name), "inputs.types")?;
    }
    Ok(())
}
