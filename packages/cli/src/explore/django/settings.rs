//! A `django-schema` proposal's settings module and import root: the module the
//! project's `manage.py`, `wsgi.py` or `asgi.py` names for
//! `DJANGO_SETTINGS_MODULE`, imported from the project's root when it is there,
//! else from the nearest directory holding it, from the naming file's own up
//! (`inputs.root`: `netbox` for `netbox/manage.py` naming `netbox.settings`).
//! A library whose only settings are its tests' (`mylib/test/manage.py`) reads
//! those, keeping the apps it ships (`inputs.apps`). Anything else leaves the
//! proposal needing `inputs.settings`, never the template's placeholder.

use super::read;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

/// A settings module and the directory it is imported from (`""` for the project's root).
type Located = (String, String);

/// Directories whose entry points a library's tests run it from.
const TESTS: [&str; 3] = ["test", "tests", "testing"];

/// Directories whose entry points are never the project's, even in a test directory.
const FOREIGN: [&str; 6] = ["vendor", "node_modules", "third_party", "site-packages", "examples", "fixtures"];

/// Sets the proposal's `inputs.settings`, and `inputs.root` and `inputs.apps` when it needs them, from the project's
/// entry points among `files`, or, when none of those names a settings module, from those in its test directories
/// among `every` (every file, sorted); or returns the configuration it needs. The apps a library ships are those with
/// migrations among `subjects` (its files outside test and vendored directories, generated ones included).
pub(super) fn prepare(definition: &mut Value, root: &Path, files: &[String], subjects: &[String], every: &[String]) -> Vec<Value> {
    if let Some(inputs) = definition["inputs"].as_object_mut() {
        inputs.remove("settings");
    }
    let project = crate::project::directory(root);
    let within = |file: &&String, names: &[&str]| file.split('/').rev().skip(1).any(|directory| names.contains(&directory));
    // Explore's own listing leaves out `test` and `tests`, but not `testing`: the project's entry points are in none.
    let (mut named, mut found) = located(&project, files.iter().filter(|file| !within(file, &TESTS)), files);
    let tests = named.is_empty();
    if tests {
        let in_tests = every.iter().filter(|file| within(file, &TESTS) && !within(file, &FOREIGN));
        (named, found) = located(&project, in_tests, every);
    }
    let message = match found.iter().collect::<Vec<_>>().as_slice() {
        [(import_root, module)] => {
            definition["inputs"]["settings"] = json!(module);
            if !import_root.is_empty() {
                definition["inputs"]["root"] = json!(import_root);
            }
            // A library's test settings install its test apps too: keep the apps it ships.
            let shipped = projections_extractor_catalog::django_app_labels(subjects, |path| read(&project.join(path)));
            if tests && !shipped.is_empty() {
                definition["inputs"]["apps"] = json!(shipped);
            }
            return Vec::new();
        }
        [] if named.is_empty() => "no manage.py, wsgi.py or asgi.py names a settings module, even in a test directory: set inputs.settings to the Django settings module, such as mysite.settings, and inputs.root to the directory it is imported from".to_owned(),
        [] => format!(
            "the settings module the project names ({}) isn't under the directory of the file that names it, or any above it: set inputs.settings to the module, and inputs.root to the directory it is imported from",
            named.iter().cloned().collect::<Vec<_>>().join(", ")
        ),
        several => format!(
            "the project names several settings modules ({}): set inputs.settings to the one to read, and inputs.root to the directory it is imported from",
            several.iter().map(|(root, module)| shown(root, module)).collect::<Vec<_>>().join(", ")
        ),
    };
    vec![json!({"kind": "configuration", "blocking": true, "message": message})]
}

fn shown(root: &str, module: &str) -> String {
    match root {
        "" => module.to_owned(),
        root => format!("{module} from {root}"),
    }
}

/// The settings modules the entry points among `entries` name, and each one found among `files` (sorted) with the
/// directory it is imported from.
fn located<'a>(project: &Path, entries: impl Iterator<Item = &'a String>, files: &[String]) -> (BTreeSet<String>, BTreeSet<Located>) {
    static NAMED: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r#"DJANGO_SETTINGS_MODULE['"]\s*(?:,|\]\s*=)\s*['"]([A-Za-z_][\w.]*)['"]"#).expect("valid pattern")
    });
    let mut named = BTreeSet::new();
    let mut found = BTreeSet::new();
    let entries = entries.filter(|file| matches!(file.rsplit('/').next(), Some("manage.py" | "wsgi.py" | "asgi.py")));
    for file in entries {
        let Some(text) = read(&project.join(file)) else { continue };
        let directory = file.rsplit_once('/').map_or("", |(directory, _)| directory);
        for module in NAMED.captures_iter(&text).map(|found| found[1].to_owned()) {
            let mut roots = std::iter::once("").chain(ancestors(directory));
            if let Some(import_root) = roots.find(|import_root| importable(&module, import_root, files)) {
                found.insert((import_root.to_owned(), module.clone()));
            }
            named.insert(module);
        }
    }
    (named, found)
}

/// `directory` and each directory above it, but not the project's root.
fn ancestors(directory: &str) -> impl Iterator<Item = &str> {
    let mut next = Some(directory).filter(|directory| !directory.is_empty());
    std::iter::from_fn(move || {
        let current = next?;
        next = current.rsplit_once('/').map(|(parent, _)| parent);
        Some(current)
    })
}

/// Whether Python imports `module` from `import_root`: its file or package is one of `files` (sorted).
fn importable(module: &str, import_root: &str, files: &[String]) -> bool {
    let path = module.replace('.', "/");
    let prefix = if import_root.is_empty() {
        String::new()
    } else {
        format!("{import_root}/")
    };
    [format!("{prefix}{path}.py"), format!("{prefix}{path}/__init__.py")]
        .iter()
        .any(|file| files.binary_search(file).is_ok())
}
