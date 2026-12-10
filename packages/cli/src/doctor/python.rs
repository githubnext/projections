//! Whether the Python `python-public-api` parses with is new enough for the project: it parses the sources with its
//! own `ast`, so one older than the project's `requires-python` fails on every module using newer syntax (PEP 758's
//! `except A, B:` before 3.14). The rule is the extractor's own ([`requires`]); this finds the interpreter it would run
//! and asks it only for its version.

use projections_extractor_catalog::candidacy::{python_public_api as layout, python_requires as requires};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The built-in extractor that parses with Python.
const EXTRACTOR: &str = "python-public-api";

/// Why the interpreter `definition` (a `python-public-api` one, of the project at `project`) parses with is older
/// than its project requires, naming the version to install and `inputs.python`.
pub(crate) fn need(project: &Path, definition: &Value) -> Option<String> {
    unmet(project, definition, |prefix| crate::python::version(prefix))
}

/// [`need`], with `version` asking an interpreter's argv prefix for its version (`Python 3.12.3`).
fn unmet(project: &Path, definition: &Value, version: impl Fn(&[String]) -> Option<String>) -> Option<String> {
    if definition["extractor"] != EXTRACTOR {
        return None;
    }
    let inputs = &definition["inputs"];
    let root = inputs["root"].as_str().unwrap_or_default().trim_end_matches('/');
    let read = |file: &str| std::fs::read_to_string(project.join(file)).ok();
    let manifest_file = if root.is_empty() {
        "pyproject.toml".to_owned()
    } else {
        format!("{root}/pyproject.toml")
    };
    let manifest = read(&manifest_file).and_then(|text| layout::manifest(&text).ok());
    let requirement = requires::declared(manifest.as_ref(), root, read)?;
    let (shown, prefix) = interpreter(&inputs["python"])?;
    requires::unmet(&requirement, &shown, &version(&prefix)?)
}

/// The interpreter the extractor runs, as it is shown and its argv prefix: the one `inputs.python` names, on `PATH` or
/// by its absolute path, else the first Python 3 of `python3`, `python` and `py -3`. `None` when there is none to ask
/// (one that's missing is reported as a missing program, and one inside the repository is refused when it runs).
fn interpreter(named: &Value) -> Option<(String, Vec<String>)> {
    let Some(program) = named.as_str() else {
        let prefix = crate::python::find("python3")?;
        return Some((prefix.join(" "), prefix));
    };
    let file = if Path::new(program).is_absolute() {
        PathBuf::from(program)
    } else if program.contains(['/', '\\']) {
        return None;
    } else {
        crate::runtime::which_in(program, &std::env::var_os("PATH")?)?
    };
    Some((program.to_owned(), vec![file.to_string_lossy().into_owned()]))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn an_interpreter_older_than_the_project_requires_is_a_need_naming_the_input() {
        let project = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(project.path().join("backend")).unwrap();
        std::fs::write(
            project.path().join("backend/pyproject.toml"),
            "[project]\nname = \"app\"\nrequires-python = \">=3.14,<4.0\"\n",
        )
        .unwrap();
        let python = std::env::current_exe().unwrap().display().to_string();
        let api = json!({"extractor": "python-public-api", "inputs": {"root": "backend", "python": python}});
        let found = super::unmet(project.path(), &api, |_| Some("Python 3.12.3".to_owned())).unwrap();
        assert!(
            found.starts_with("backend/pyproject.toml requires Python >=3.14,<4.0, but "),
            "{found}"
        );
        assert!(found.contains("is Python 3.12"), "{found}");
        assert!(found.contains("install Python 3.14 or newer and set inputs.python"), "{found}");
        assert_eq!(super::unmet(project.path(), &api, |_| Some("Python 3.14.0".to_owned())), None);
        // A project that requires nothing, and other extractors, need nothing.
        let root = json!({"extractor": "python-public-api", "inputs": {"python": python}});
        assert_eq!(super::unmet(project.path(), &root, |_| Some("Python 3.9.0".to_owned())), None);
        let deps = json!({"extractor": "python-dependencies", "inputs": {"root": "backend", "python": python}});
        assert_eq!(super::unmet(project.path(), &deps, |_| Some("Python 3.9.0".to_owned())), None);
    }
}
