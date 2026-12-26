//! The rules `projections explore` finds a Django project's apps with, before anything runs: the directories holding a
//! `migrations/` package ([`discover`]), those it leaves out by default ([`DEFAULT_EXCLUDE`], [`Globs`]) and the label
//! each app's `apps.py` gives it ([`label`]), so explore keeps the apps `django-schema` reads in a library's test
//! settings ([`app_labels`]).
//!
//! The `django-migrations` built-in reads apps with the same rules, in Python: its library, `projections_django.migrations`
//! (`packages/extractors/sdk-python/django`), has its own copy, and a test runs both over the same layouts so they never
//! drift (`tests/agreement.rs`). This copy reads only what an `apps.py` declares a label with, a line at a top-level
//! class's body (`label = 'shop'`, `default = True`); the library reads its Python.

use anyhow::Result;
use projections_extractor_sdk::glob;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

/// App directories `django-migrations` leaves out when `inputs.exclude` isn't set.
pub const DEFAULT_EXCLUDE: [&str; 8] = [
    "**/test/**",
    "**/tests/**",
    "**/testing/**",
    "**/fixtures/**",
    "**/examples/**",
    "**/vendor/**",
    "**/site-packages/**",
    "**/node_modules/**",
];

/// A class body's `label = '…'`, a string literal without escapes.
static LABEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^label\s*=\s*(?:'([^'\\]*)'|"([^"\\]*)")\s*(?:#.*)?$"#).expect("a valid pattern"));

/// A class body's `default = True`.
static DEFAULT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^default\s*=\s*True\s*(?:#.*)?$").expect("a valid pattern"));

/// Globs over app directories; one ending in `/**` also matches the directory itself.
pub struct Globs(Vec<Regex>);

impl Globs {
    pub fn new(patterns: &[String]) -> Result<Self> {
        let mut compiled = Vec::new();
        for pattern in patterns {
            let pattern = pattern.trim_start_matches("./").trim_end_matches('/');
            compiled.push(glob(pattern)?);
            if let Some(directory) = pattern.strip_suffix("/**") {
                compiled.push(glob(directory)?);
            }
        }
        Ok(Globs(compiled))
    }

    pub fn matches(&self, directory: &str) -> bool {
        self.0.iter().any(|glob| glob.is_match(directory))
    }
}

/// The apps in `files` (sorted): each directory holding a `migrations/` package, and the migration modules in it (not
/// `__init__.py`, nor modules Django skips: those starting with `_` or `~`).
pub fn discover(files: &[String]) -> BTreeMap<String, Vec<String>> {
    let mut apps: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for file in files {
        let Some((package, module)) = file.rsplit_once('/') else { continue };
        let directory = match package.rsplit_once('/') {
            Some((directory, "migrations")) => directory,
            None if package == "migrations" => "",
            _ => continue,
        };
        if !module.ends_with(".py") || module.starts_with(['_', '~']) || directory.is_empty() {
            continue;
        }
        if files.binary_search(&format!("{package}/__init__.py")).is_err() {
            continue;
        }
        apps.entry(directory.to_owned()).or_default().push(file.clone());
    }
    apps
}

/// The label an app's `apps.py` (its text) gives it: an `AppConfig`'s `label`, the `default = True` one's when several
/// do, else its directory's name.
pub fn label(directory: &str, apps_py: Option<&str>) -> String {
    let name = directory.rsplit('/').next().unwrap_or(directory).to_owned();
    let Some(source) = apps_py else {
        return name;
    };
    let mut labelled: Vec<(String, bool)> = Vec::new();
    let mut class: Option<(Option<String>, bool)> = None;
    let mut indent = None;
    let mut finish = |class: Option<(Option<String>, bool)>| {
        if let Some((Some(label), default)) = class {
            labelled.push((label, default));
        }
    };
    for line in source.lines() {
        let text = line.trim_start();
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        let depth = line.len() - text.len();
        if depth == 0 {
            finish(class.take());
            indent = None;
            if text.starts_with("class ") || text.starts_with("class\t") {
                class = Some((None, false));
            }
            continue;
        }
        let Some((label, default)) = class.as_mut() else { continue };
        // The class body's own statements, at its first line's indentation; a method's body is deeper.
        if *indent.get_or_insert(depth) != depth {
            continue;
        }
        let text = text.trim_end();
        if let Some(found) = LABEL.captures(text) {
            *label = found.get(1).or(found.get(2)).map(|value| value.as_str().to_owned());
        } else if DEFAULT.is_match(text) {
            *default = true;
        }
    }
    finish(class);
    labelled
        .iter()
        .find(|(_, default)| *default)
        .or(labelled.first())
        .map_or(name, |(label, _)| label.clone())
}

/// The labels of the apps among `files` (sorted) that `django-migrations` reads by default, outside test, fixture,
/// example and vendored directories, each as its `apps.py` labels it; `read` gives an `apps.py`'s text.
pub fn app_labels(files: &[String], read: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let Ok(exclude) = Globs::new(&DEFAULT_EXCLUDE.map(str::to_owned)) else {
        return Vec::new();
    };
    let labels: BTreeSet<String> = discover(files)
        .into_keys()
        .filter(|directory| !exclude.matches(directory))
        .map(|directory| {
            let apps_py = format!("{directory}/apps.py");
            let source = files.binary_search(&apps_py).ok().and_then(|_| read(&apps_py));
            label(&directory, source.as_deref())
        })
        .collect();
    labels.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apps_are_directories_with_a_migrations_package() {
        let files: Vec<String> = [
            "shop/migrations/0001_initial.py",
            "shop/migrations/__init__.py",
            "shop/migrations/_helpers.py",
            "alembic/migrations/env.py",
            "migrations/0001.py",
            "migrations/__init__.py",
        ]
        .iter()
        .map(|f| (*f).to_owned())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
        let apps = discover(&files);
        assert_eq!(apps.keys().collect::<Vec<_>>(), ["shop"]);
        assert_eq!(apps["shop"], ["shop/migrations/0001_initial.py"]);
    }

    #[test]
    fn globs_ending_in_a_double_star_match_their_directory() {
        let globs = Globs::new(&DEFAULT_EXCLUDE.map(str::to_owned)).unwrap();
        assert!(globs.matches("tests"));
        assert!(globs.matches("wagtail/test/testapp"));
        assert!(!globs.matches("wagtail/contrib/forms"));
        let apps = Globs::new(&["wagtail/*".to_owned()]).unwrap();
        assert!(apps.matches("wagtail/images") && !apps.matches("wagtail"));
    }

    #[test]
    fn an_app_config_label_names_the_app() {
        let source = "from django.apps import AppConfig\n\nclass Other(AppConfig):\n    label = 'x'\n\nclass Core(AppConfig):\n    name = 'shop.core'\n    label = \"shopcore\"  # its own\n    default = True\n\n    def ready(self):\n        label = 'not'\n";
        assert_eq!(label("shop/core", Some(source)), "shopcore");
        assert_eq!(label("shop/core", Some("class Other(AppConfig):\n    label = 'x'\n")), "x");
        assert_eq!(label("shop/core", None), "core");
    }
}
