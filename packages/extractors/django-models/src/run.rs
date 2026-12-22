//! Running the helper: the inputs it reads, the environment it runs in and the facts it writes, or the extraction a
//! definition needs no Django for.

use crate::Options;
use crate::constants::{HELPER_DIRECTORY, HELPER_FILE, INSTALLED_HELPER, SCHEMA};
use anyhow::Result;
use projections_extractor_sdk::{Context, Diagnostic, extraction, fail, parse_json, pre_exported_snapshot, strings};
use serde_json::Value;
use std::path::Path;

/// What reading a definition gives.
pub enum Read {
    /// An extraction as it is: a pre-exported snapshot, or the empty one of a revision without the settings module.
    Extraction(Value),
    /// The facts the helper wrote, which a composition draws the extraction from.
    Facts(Value),
}

/// Reads what the definition `cx` runs names, as `options` say ([`crate::Options`], checked as their inputs are before
/// anything runs): its pre-exported snapshot, nothing for a revision without its settings module, or else the facts the
/// helper writes after initializing Django with the project's own Python.
pub fn read(cx: &Context, options: &Options) -> Result<Read> {
    crate::options::check(options)?;
    let (root, d) = (cx.root(), cx.definition());
    if let Some(snapshot) = &options.snapshot {
        let extraction = pre_exported_snapshot(cx, snapshot).map_err(|error| {
            crate::failure::failing(
                "The pre-exported schema inputs.snapshot names can't be read: export it again as database/v0",
                None,
                error,
            )
        })?;
        return Ok(Read::Extraction(extraction));
    }
    cx.require_trust().map_err(|error| {
        fail(
            "Loading the Django models runs the project's code: review it and pass --trust, or set inputs.snapshot",
            Some(Diagnostic::new(format!("{error:#}"))),
        )
    })?;
    let names = d["execution"]
        .get("environment")
        .map(|v| strings(v, "execution.environment"))
        .transpose()
        .map_err(|error| {
            fail(
                "execution.environment isn't a list of variable names: set it to the names of the variables Django needs",
                Some(Diagnostic::new(format!("{error:#}"))),
            )
        })?
        .unwrap_or_default();
    let mut env = cx.environment(&names);
    env.insert("PYTHONDONTWRITEBYTECODE".into(), "1".into());
    if let Some(settings) = &options.settings {
        env.insert("DJANGO_SETTINGS_MODULE".into(), settings.clone());
    }
    if !env.get("DJANGO_SETTINGS_MODULE").is_some_and(|s| !s.trim().is_empty()) {
        return Err(fail(
            "No Django settings module is named: set inputs.settings, or name DJANGO_SETTINGS_MODULE in execution.environment",
            Some(Diagnostic::new(
                "Django requires inputs.settings or an explicitly supplied DJANGO_SETTINGS_MODULE environment variable",
            )),
        ));
    }
    let root_input = options.root.as_deref();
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
    if !helper.is_file() {
        return Err(fail(
            "The Python helper that ships with Projections is missing: reinstall Projections",
            Some(Diagnostic::new(format!(
                "Django collection requires the installed Python helper assets ({})",
                helper.display()
            ))),
        ));
    }
    let request = serde_json::to_string(&crate::options::helper_request(cx.request(), options))?;
    let output = cx
        .tool(&options.python)
        .arg(helper.to_string_lossy())
        .dir(root)
        .stdin(request)
        .envs(env)
        .purpose("Loading the project's Django models")
        .run()?
        .stdout;
    Ok(Read::Facts(parse_json(&output)?))
}

/// Whether the revision has a file that could be the settings `module`: a
/// `<module path>.py` or `<module path>/__init__.py` at any depth, or in `root`
/// when the definition names the import root.
pub fn settings_exist(cx: &Context, module: &str, root: Option<&str>) -> Result<bool> {
    if let Some(root) = root {
        crate::options::check_root(root)?;
    }
    let path = module.replace('.', "/");
    // `site/.`, `./site/` and, on Windows, `site\.` are `site`, as Python resolves them.
    let under = match root
        .map(projections_extractor_sdk::repository_path)
        .transpose()
        .map_err(|error| crate::options::invalid("root", &error))?
    {
        Some(root) if !root.is_empty() => format!("{root}/"),
        Some(_) => String::new(),
        None => "**/".to_owned(),
    };
    let patterns = [format!("{under}{path}.py"), format!("{under}{path}/__init__.py")];
    cx.subject_matches_any(&patterns.each_ref().map(String::as_str), cx.files()?)
}
