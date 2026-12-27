//! The rules `projections explore` finds a Django project's apps with, before anything runs: the directories holding a
//! `migrations/` package ([`discover`]), those it leaves out by default ([`DEFAULT_EXCLUDE`], [`Globs`]) and the label
//! each app's `apps.py` gives it ([`label`]), so explore keeps the apps `django-schema` reads in a library's test
//! settings ([`app_labels`]).
//!
//! The `django-migrations` built-in reads apps with the same rules, in Python: its library, `projections_django.migrations`
//! (`packages/extractors/sdk-python/django`), has its own copy, and a test runs both over the same layouts so they never
//! drift (`tests/agreement.rs`). This copy reads an `apps.py` in the library's logical lines and strings ([`lex`]),
//! and of each top-level class body's assignments only those a label is declared with (`label = 'shop'`,
//! `default = True`).

mod lex;

use anyhow::Result;
use lex::{Kind, Line, Token, tokenize};
use projections_extractor_sdk::glob;
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};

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
/// do, else its directory's name. `None` for an `apps.py` the library can't read.
pub fn label(directory: &str, apps_py: Option<&str>) -> Option<String> {
    let name = directory.rsplit('/').next().unwrap_or(directory).to_owned();
    let Some(source) = apps_py else {
        return Some(name);
    };
    let lines = tokenize(source, "apps.py").ok()?;
    let mut labelled: Vec<(String, bool)> = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let line = &lines[index];
        index += 1;
        let body_start = index;
        while index < lines.len() && lines[index].indent > 0 {
            index += 1;
        }
        let class = line.indent == 0 && line.tokens[0].kind == Kind::Name && line.tokens[0].text == "class";
        if !class {
            continue;
        }
        let body = &lines[body_start..index];
        // The class body's own statements, at its first line's indentation; a method's body is deeper. The last
        // assignment to a name is its value.
        let indent = body.first().map_or(0, |line| line.indent);
        let assigned = |name: &str| {
            body.iter()
                .filter(|line| line.indent == indent)
                .filter_map(|line| assignment(line, name))
                .next_back()
        };
        if let Some(Some(Literal::Text(label))) = assigned("label") {
            labelled.push((label, matches!(assigned("default"), Some(Some(Literal::True)))));
        }
    }
    Some(
        labelled
            .iter()
            .find(|(_, default)| *default)
            .or(labelled.first())
            .map_or(name, |(label, _)| label.clone()),
    )
}

/// What a label is declared with: a string, or `True`.
enum Literal {
    Text(String),
    True,
}

/// The value `line` assigns `name` (`name = value`): `Some(None)` for a value that is neither a string nor `True`, and
/// `None` for another statement.
fn assignment(line: &Line, name: &str) -> Option<Option<Literal>> {
    let [target, equals, value @ ..] = line.tokens.as_slice() else {
        return None;
    };
    if target.kind != Kind::Name || target.text != name || equals.kind != Kind::Op || equals.text != "=" {
        return None;
    }
    Some(literal(unwrapped(value)))
}

/// `tokens` without the brackets of a parenthesized expression around them all (`('shop')`).
fn unwrapped(mut tokens: &[Token]) -> &[Token] {
    while let [open, inner @ .., close] = tokens {
        let bracket = |token: &Token, text: &str| token.kind == Kind::Op && token.text == text;
        if !bracket(open, "(") || !bracket(close, ")") {
            break;
        }
        // The brackets enclose all of it, with no comma: a tuple isn't a string.
        let mut depth = 0usize;
        let mut encloses = true;
        for token in inner.iter().filter(|token| token.kind == Kind::Op) {
            match token.text.as_str() {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" if depth == 0 => encloses = false,
                ")" | "]" | "}" => depth -= 1,
                "," if depth == 0 => return &[],
                _ => {}
            }
        }
        if !encloses {
            break;
        }
        tokens = inner;
    }
    tokens
}

/// The literal `tokens` write: adjacent strings joined, or `True`.
fn literal(tokens: &[Token]) -> Option<Literal> {
    if let [token] = tokens
        && token.kind == Kind::Name
        && token.text == "True"
    {
        return Some(Literal::True);
    }
    let mut text = String::new();
    for token in tokens {
        match &token.kind {
            Kind::Str {
                text: value,
                opaque: false,
            } => text.push_str(value),
            _ => return None,
        }
    }
    (!tokens.is_empty()).then_some(Literal::Text(text))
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
        .filter_map(|directory| {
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
        assert_eq!(label("shop/core", Some(source)).as_deref(), Some("shopcore"));
        assert_eq!(
            label("shop/core", Some("class Other(AppConfig):\n    label = 'x'\n")).as_deref(),
            Some("x")
        );
        assert_eq!(label("shop/core", None).as_deref(), Some("core"));
        assert_eq!(label("shop/core", Some("class Other(AppConfig):\n    label = 'x\n")), None);
    }
}
