//! Running the helper: the inputs it reads, the environment it runs in and the facts it writes, or the extraction a
//! definition needs no Django for.

use crate::constants::{DEFAULT_PYTHON, HELPER_DIRECTORY, HELPER_FILE, INSTALLED_HELPER, SCHEMA};
use anyhow::{Context as _, Result, ensure};
use projections_extractor_sdk::{Context, execute, extraction, input, parse_json, pre_exported_schema, strings};
use serde_json::Value;
use std::path::Path;

/// What reading a definition gives.
pub enum Read {
    /// An extraction as it is: a pre-exported snapshot, or the empty one of a revision without the settings module.
    Extraction(Value),
    /// The facts the helper wrote, which a composition draws the extraction from.
    Facts(Value),
}

/// Reads what the definition `cx` runs names: its pre-exported snapshot, nothing for a revision without its settings
/// module, or else the facts the helper writes after initializing Django with the project's own Python.
pub fn read(cx: &Context) -> Result<Read> {
    let (root, d) = (cx.root(), cx.definition());
    if d["inputs"].get("snapshot").is_some() {
        return Ok(Read::Extraction(pre_exported_schema(cx, d)?));
    }
    cx.require_trust()?;
    ensure!(
        d["inputs"].get("env").is_none(),
        "Django environment values must come from the per-invocation source via execution.environment, never inputs.env"
    );
    let names = d["execution"]
        .get("environment")
        .map(|v| strings(v, "execution.environment"))
        .transpose()?
        .unwrap_or_default();
    let mut env = cx.environment(&names);
    env.insert("PYTHONDONTWRITEBYTECODE".into(), "1".into());
    if d["inputs"].get("settings").is_some() {
        env.insert("DJANGO_SETTINGS_MODULE".into(), input(d, "settings", None)?.into());
    }
    ensure!(
        env.get("DJANGO_SETTINGS_MODULE").is_some_and(|s| !s.trim().is_empty()),
        "Django requires inputs.settings or an explicitly supplied DJANGO_SETTINGS_MODULE environment variable"
    );
    let root_input = match d["inputs"].get("root") {
        Some(value) => Some(projections_extractor_sdk::text(value, "inputs.root")?),
        None => None,
    };
    if let Some(directory) = root_input {
        projections_extractor_sdk::relative_path(directory).context("inputs.root must be a directory relative to the project")?;
    }
    // A revision without the settings module (before the project was added) has no
    // schema. Without inputs.root its file may be anywhere Python could import it
    // from (a `src/` layout, beside `manage.py`), so only a revision with none
    // anywhere lacks it; with it, the module is under that directory.
    if !settings_exist(cx, env["DJANGO_SETTINGS_MODULE"].trim(), root_input)? {
        return Ok(Read::Extraction(extraction(SCHEMA, vec![], vec![], None)));
    }
    let helper = cx.helper(
        INSTALLED_HELPER,
        Path::new(env!("CARGO_MANIFEST_DIR")).join(HELPER_DIRECTORY).join(HELPER_FILE),
    )?;
    ensure!(helper.is_file(), "Django collection requires the installed Python helper assets");
    let request = serde_json::to_string(&cx.request())?;
    let output = execute(
        cx,
        root,
        vec![
            input(d, "python", Some(DEFAULT_PYTHON))?.into(),
            helper.to_string_lossy().into_owned(),
        ],
        Some(&request),
        env,
        true,
        Some("Loading the project's Django models"),
    )?;
    Ok(Read::Facts(parse_json(&output)?))
}

/// Whether the revision has a file that could be the settings `module`: a
/// `<module path>.py` or `<module path>/__init__.py` at any depth, or in `root`
/// when the definition names the import root.
pub fn settings_exist(cx: &Context, module: &str, root: Option<&str>) -> Result<bool> {
    let path = module.replace('.', "/");
    // `site/.`, `./site/` and, on Windows, `site\.` are `site`, as Python resolves them.
    let under = match root.map(projections_extractor_sdk::repository_path).transpose()? {
        Some(root) if !root.is_empty() => format!("{root}/"),
        Some(_) => String::new(),
        None => "**/".to_owned(),
    };
    let patterns = [format!("{under}{path}.py"), format!("{under}{path}/__init__.py")];
    cx.subject_matches_any(&patterns.each_ref().map(String::as_str), cx.files()?)
}
