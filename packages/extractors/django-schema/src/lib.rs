//! Initialized Django application model registry.
//!
//! Runs `helper/django_schema.py` with the project's own Python environment.

use anyhow::{Context as _, Result, ensure};
use projections_extractor_sdk::{
    Context, Descriptor, Trust, database_extraction, execute, extraction, input, parse_json, pre_exported_schema, strings,
};
use serde_json::{Value, json};
use std::path::Path;

pub const ID: &str = "django-schema";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Django schema",
        description: "Initialized Django application model registry",
        schema: "database/v0",
        renderer: "database",
        trust: Trust::WhenExecutingTools,
        access: projections_extractor_sdk::Access::Checkout,
        determinism: projections_extractor_sdk::Determinism::Environmental,
        inputs: json!({
            "settings": "Django settings module",
            "root": "The directory the Django project's packages are imported from, relative to the project (the one holding manage.py, for a project in a subdirectory); default the project's root",
            "apps": "The app labels whose tables to keep; default every installed app",
            "python": "Python interpreter with the project's dependencies, such as ./.venv/bin/python; default python3",
            "database": "Database alias whose backend gives column types; default default",
            "snapshot": "Pre-exported effective schema",
        }),
        template_inputs: Some(json!({"settings":"app.settings"})),
        template_execution: None,
        detects: &["**/models.py", "**/models/__init__.py"],
    }
}

pub fn requires_trust(inputs: &Value) -> bool {
    inputs.get("snapshot").is_none()
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let snapshot = named(inputs, &["snapshot"]);
    if !snapshot.is_empty() {
        return snapshot;
    }
    under_input(
        inputs,
        "root",
        &[
            "**/models.py",
            "**/models/**",
            "**/migrations/**",
            "**/settings*.py",
            "**/settings/**",
            "**/apps.py",
        ],
    )
}

/// The programs this extractor runs with `inputs`, which `projections doctor` and `explore` check are installed.
pub fn programs(inputs: &Value) -> Vec<projections_extractor_sdk::Program> {
    if inputs.get("snapshot").is_some() {
        return Vec::new();
    }
    vec![projections_extractor_sdk::Program::named(
        inputs,
        "python",
        "python3",
        "install Python 3 (https://www.python.org/downloads/) with the project's Django",
    )]
}

pub fn collect(cx: &Context) -> Result<Value> {
    let (root, d) = (cx.root(), cx.definition());
    if d["inputs"].get("snapshot").is_some() {
        return pre_exported_schema(cx, d);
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
        return Ok(extraction("database/v0", vec![], vec![], None));
    }
    let helper = cx.helper(
        "helpers/python/django_schema.py",
        Path::new(env!("CARGO_MANIFEST_DIR")).join("helper").join("django_schema.py"),
    )?;
    ensure!(helper.is_file(), "Django collection requires the installed Python helper assets");
    let request = serde_json::to_string(&cx.request())?;
    let output = execute(
        cx,
        root,
        vec![input(d, "python", Some("python3"))?.into(), helper.to_string_lossy().into_owned()],
        Some(&request),
        env,
        true,
    )?;
    database_extraction(parse_json(&output)?)
}

/// Whether the revision has a file that could be the settings `module`: a
/// `<module path>.py` or `<module path>/__init__.py` at any depth, or in `root`
/// when the definition names the import root.
fn settings_exist(cx: &Context, module: &str, root: Option<&str>) -> Result<bool> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use projections_extractor_sdk::testing;
    use std::fs;

    #[test]
    fn a_revision_without_the_settings_module_is_absent_and_runs_nothing() {
        let root = tempfile::tempdir().unwrap();
        let root = root.path().canonicalize().unwrap();
        let definition = json!({"id": "schema", "extractor": ID, "inputs": {"settings": "shop.settings"}});
        // The context's tools are missing, so reaching Python would fail.
        let extraction = testing::extract(&testing::trusted(&root, definition.clone()), collect).unwrap();
        assert_eq!(extraction["presence"], "absent");
        assert_eq!(
            extraction["missingInputs"],
            json!(["**/shop/settings.py", "**/shop/settings/__init__.py"])
        );
        projections_extractor_sdk::normalize_extraction(&extraction).unwrap();
        // A package of settings in a `src/` layout is there: Python runs.
        fs::create_dir_all(root.join("src/shop/settings")).unwrap();
        fs::write(root.join("src/shop/settings/__init__.py"), "").unwrap();
        let cx = testing::trusted(&root, definition);
        assert!(settings_exist(&cx, "shop.settings", None).unwrap());
        assert!(cx.missing_inputs().is_empty());
        // With inputs.root, only the module under it counts.
        let cx = testing::trusted(&root, json!({"id": "schema", "extractor": ID}));
        assert!(settings_exist(&cx, "shop.settings", Some("src")).unwrap());
        assert!(settings_exist(&cx, "shop.settings", Some("./src/.")).unwrap());
        assert!(!settings_exist(&cx, "shop.settings", Some("web")).unwrap());
        assert_eq!(cx.missing_inputs(), ["web/shop/settings.py", "web/shop/settings/__init__.py"]);
    }
}
