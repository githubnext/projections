//! What setuptools declares outside `pyproject.toml`, read without running anything: `setup.cfg`'s `[options]
//! install_requires` and `[options.extras_require]`, `install_requires` and `extras_require` passed to `setup()` in
//! `setup.py` as literals, and the files a `file:` directive names (in `setup.cfg`, or `[tool.setuptools.dynamic]`).
//! `setup.py` is tokenized, never run, so a value it computes isn't read: [`Setuptools::unread`] says where.

use crate::graph::Project;
use crate::model::{DEPENDENCIES, Declaration, OPTIONAL};
use crate::pyproject::{Manifest, declares, dependency};
use crate::requirement::normalize;
use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, repository_path};
use serde_json::{Value, json};
use setup_cfg::{CfgValue, setup_cfg};
use setup_py::{Argument, extras_table, setup_py, strings};

mod setup_cfg;
mod setup_py;
#[cfg(test)]
mod tests;
mod tokens;

/// setuptools' declarative configuration.
pub const SETUP_CFG: &str = "setup.cfg";
/// setuptools' setup script.
pub const SETUP_PY: &str = "setup.py";

/// What a project's setuptools configuration declares.
#[derive(Debug, Default)]
pub struct Setuptools {
    /// The dependencies and extras it declares where they can be read without running anything.
    pub declarations: Vec<Declaration>,
    /// Whether it declares the project's dependencies or extras at all, read or not.
    pub declares: bool,
    /// What it declares that isn't read, each located where it is declared, its message a sentence the extraction's
    /// limitations can say.
    pub unread: Vec<Diagnostic>,
}

/// Which of the project's dependency lists setuptools takes from outside `[project]`: all of them without a `[project]`
/// table, else only those its `dynamic` names (PEP 621), so `install_requires` beside a static `[project]` is ignored,
/// as setuptools ignores it. `None` for a Poetry project without `[project]`, which declares them in `[tool.poetry]`.
fn outside(manifest: Option<&Manifest>) -> Option<(bool, bool)> {
    let Some(document) = manifest.map(|manifest| &manifest.document) else {
        return Some((true, true));
    };
    let Some(project) = document.get("project") else {
        return document["tool"].get("poetry").is_none().then_some((true, true));
    };
    let dynamic = |key: &str| {
        project["dynamic"]
            .as_array()
            .is_some_and(|keys| keys.iter().any(|item| item.as_str() == Some(key)))
    };
    Some((dynamic("dependencies"), dynamic("optional-dependencies")))
}

/// What the project in `base` (empty for the repository's root, else ending in `/`) declares through setuptools,
/// beside its root `manifest`. `read` reads a repository file, `None` when the revision doesn't have it.
pub fn read(manifest: Option<&Manifest>, base: &str, read: &dyn Fn(&str) -> Result<Option<String>>) -> Result<Setuptools> {
    let mut setuptools = Setuptools::default();
    let Some((dependencies, extras)) = outside(manifest) else {
        return Ok(setuptools);
    };
    let (cfg_path, py_path) = (format!("{base}{SETUP_CFG}"), format!("{base}{SETUP_PY}"));
    let cfg = read(&cfg_path)?.map(|text| setup_cfg(&text)).unwrap_or_default();
    let py = read(&py_path)?.map(|text| setup_py(&text));
    let dynamic = manifest.map(|manifest| &manifest.document["tool"]["setuptools"]["dynamic"]);

    if dependencies {
        if let Some(directive) = dynamic.and_then(|dynamic| dynamic.get("dependencies")) {
            setuptools.declares = true;
            let path = manifest.map(|manifest| manifest.path.as_str()).unwrap_or_default();
            let items = setuptools.directive(directive, base, path, "tool.setuptools.dynamic.dependencies", read)?;
            setuptools.declare(items, DEPENDENCIES, None, None);
        } else if let Some(argument) = py.as_ref().and_then(|py| py.install_requires.as_ref()) {
            setuptools.declares = true;
            match argument.value.as_ref().and_then(strings) {
                Some(items) => setuptools.declare(evidenced(&py_path, items), DEPENDENCIES, None, None),
                None => setuptools.unread.push(computed(&py_path, "install_requires", argument.line)),
            }
        } else if let Some(value) = &cfg.install_requires {
            setuptools.declares = true;
            let items = setuptools.cfg_list(value, base, &cfg_path, read)?;
            setuptools.declare(items, DEPENDENCIES, None, None);
        } else if let Some(line) = py.as_ref().and_then(|py| py.splat) {
            setuptools.declares = true;
            setuptools.unread.push(splatted(&py_path, "install_requires", line));
        } else if py.as_ref().is_some_and(|py| !py.called) {
            setuptools.declares = true;
            let message = format!(
                "{py_path} has no setup() call this extractor can read without running it, so any install_requires it passes isn't read"
            );
            setuptools.unread.push(Diagnostic::new(message).at(&py_path, None));
        }
    } else if let Some(line) = ignored(py.as_ref().and_then(|py| py.install_requires.as_ref()), &cfg.install_requires) {
        setuptools.declares = true;
        setuptools
            .unread
            .push(static_project(manifest, "install_requires", "dependencies", line));
    }

    if extras {
        if let Some(table) = dynamic.and_then(|dynamic| dynamic.get("optional-dependencies")) {
            setuptools.declares = true;
            let path = manifest.map(|manifest| manifest.path.as_str()).unwrap_or_default();
            for (extra, directive) in table.as_object().into_iter().flatten() {
                let label = format!("tool.setuptools.dynamic.optional-dependencies.{extra}");
                let items = setuptools.directive(directive, base, path, &label, read)?;
                setuptools.declare(items, OPTIONAL, Some(extra), None);
            }
        } else if let Some(argument) = py.as_ref().and_then(|py| py.extras_require.as_ref()) {
            setuptools.declares = true;
            match argument.value.as_ref().and_then(extras_table) {
                Some(table) => {
                    for (key, items) in table {
                        let (extra, marker) = key.split_once(':').unwrap_or((key.as_str(), ""));
                        let marker = Some(marker.trim()).filter(|marker| !marker.is_empty());
                        let extra = Some(extra.trim()).filter(|extra| !extra.is_empty());
                        let kind = if extra.is_some() { OPTIONAL } else { DEPENDENCIES };
                        setuptools.declare(evidenced(&py_path, items), kind, extra, marker);
                    }
                }
                None => setuptools.unread.push(computed(&py_path, "extras_require", argument.line)),
            }
        } else if !cfg.extras_require.is_empty() {
            setuptools.declares = true;
            for (extra, value) in &cfg.extras_require {
                let items = setuptools.cfg_list(value, base, &cfg_path, read)?;
                setuptools.declare(items, OPTIONAL, Some(extra), None);
            }
        }
    } else if let Some(line) = ignored(
        py.as_ref().and_then(|py| py.extras_require.as_ref()),
        &cfg.extras_require.first().map(|(_, value)| value.clone()),
    ) {
        setuptools.declares = true;
        setuptools
            .unread
            .push(static_project(manifest, "extras_require", "optional-dependencies", line));
    }
    Ok(setuptools)
}

impl Setuptools {
    /// Puts its declarations in the root project of `projects`, adding one where a uv workspace's root declares
    /// nothing in its manifest: setuptools declares dependencies for it.
    pub fn apply(&mut self, projects: &mut Vec<Project>) {
        if self.declarations.is_empty() {
            return;
        }
        if projects.first().is_none_or(|project| !project.directory.is_empty()) {
            projects.insert(0, Project::default());
        }
        projects[0].declarations.append(&mut self.declarations);
    }

    /// Whether anything declares the dependencies of `projects` where this extractor reads them, beside a lockfile or
    /// requirements files: it, a project's declarations, or a manifest's dependency tables, empty or not.
    pub fn declared(&self, projects: &[Project]) -> bool {
        self.declares
            || projects
                .iter()
                .any(|project| !project.declarations.is_empty() || project.document.as_ref().is_some_and(declares))
    }
}

/// One requirement as written, with the file and line declaring it.
struct Item {
    text: String,
    file: String,
    line: usize,
}

fn evidenced(file: &str, items: Vec<(usize, String)>) -> Vec<Item> {
    items
        .into_iter()
        .map(|(line, text)| Item {
            text,
            file: file.to_owned(),
            line,
        })
        .collect()
}

impl Setuptools {
    /// Declares each of `items` that names a package as `kind`, for `extra`, under `marker` too.
    fn declare(&mut self, items: Vec<Item>, kind: &'static str, extra: Option<&str>, marker: Option<&str>) {
        for item in items {
            let Some(mut dependency) = dependency(&item.text) else {
                continue;
            };
            if let Some(marker) = marker {
                dependency.marker = Some(match dependency.marker {
                    Some(own) => format!("({marker}) and ({own})"),
                    None => marker.to_owned(),
                });
            }
            self.declarations.push(Declaration {
                kind,
                group: extra.map(normalize),
                file: None,
                dependency,
                pinned: None,
                evidence: json!([{"kind":"manifest","source":item.file,"location":{"line":item.line}}]),
            });
        }
    }

    /// A `setup.cfg` requirements list: its lines, else its value split at `;`, or the files a `file:` directive names,
    /// as setuptools reads one.
    fn cfg_list(&mut self, value: &CfgValue, base: &str, path: &str, read: &dyn Fn(&str) -> Result<Option<String>>) -> Result<Vec<Item>> {
        let first = value.lines.first().map(|(_, text)| text.as_str()).unwrap_or_default();
        if let Some(files) = first.strip_prefix("file:") {
            let files: Vec<String> = files.split(',').map(|file| file.trim().to_owned()).collect();
            return self.files(&files, base, path, value.line, read);
        }
        let items = if value.multiline {
            value.lines.iter().map(|(line, text)| (*line, text.clone())).collect()
        } else {
            first.split(';').map(|text| (value.line, text.to_owned())).collect()
        };
        Ok(evidenced(path, items))
    }

    /// A `[tool.setuptools.dynamic]` entry: a `file` directive (one path or several), whose files' lines are the
    /// requirements. Another directive isn't read.
    fn directive(
        &mut self,
        directive: &Value,
        base: &str,
        path: &str,
        label: &str,
        read: &dyn Fn(&str) -> Result<Option<String>>,
    ) -> Result<Vec<Item>> {
        let files: Option<Vec<String>> = match &directive["file"] {
            Value::String(file) => Some(vec![file.clone()]),
            Value::Array(files) => files.iter().map(|file| file.as_str().map(str::to_owned)).collect(),
            _ => None,
        };
        match files {
            Some(files) => self.files(&files, base, path, 0, read),
            None => {
                self.unread.push(
                    Diagnostic::new(format!(
                        "{path}'s {label} isn't a file directive, so the dependencies it declares aren't read"
                    ))
                    .at(path, None),
                );
                Ok(vec![])
            }
        }
    }

    /// Each requirement line of `files`, relative to the project, that a directive at `line` of `path` names.
    fn files(
        &mut self,
        files: &[String],
        base: &str,
        path: &str,
        line: usize,
        read: &dyn Fn(&str) -> Result<Option<String>>,
    ) -> Result<Vec<Item>> {
        let mut items = vec![];
        for file in files.iter().filter(|file| !file.is_empty()) {
            let text = match repository_path(&format!("{base}{file}")) {
                Ok(resolved) => read(&resolved)?.map(|text| (resolved, text)),
                Err(_) => None,
            };
            let Some((resolved, text)) = text else {
                let message = format!("{path} names {file} for its requirements, which the revision doesn't have, so they aren't read");
                self.unread
                    .push(Diagnostic::new(message).at(path, Some(line as u64).filter(|line| *line > 0)));
                continue;
            };
            for (index, text) in text.lines().enumerate() {
                let text = without_comment(text);
                if !text.is_empty() {
                    items.push(Item {
                        text: text.to_owned(),
                        file: resolved.clone(),
                        line: index + 1,
                    });
                }
            }
        }
        Ok(items)
    }
}

/// The line of an `install_requires` or `extras_require` that a static `[project]` table makes setuptools ignore.
fn ignored(py: Option<&Argument>, cfg: &Option<CfgValue>) -> Option<(String, usize)> {
    py.map(|argument| (SETUP_PY.to_owned(), argument.line))
        .or_else(|| cfg.as_ref().map(|value| (SETUP_CFG.to_owned(), value.line)))
}

fn static_project(manifest: Option<&Manifest>, key: &str, field: &str, (file, line): (String, usize)) -> Diagnostic {
    let manifest = manifest.map(|manifest| manifest.path.as_str()).unwrap_or("pyproject.toml");
    let directory = manifest.strip_suffix("pyproject.toml").unwrap_or_default();
    let file = format!("{directory}{file}");
    Diagnostic::new(format!(
        "{file} declares {key}, which setuptools ignores, and so does this extractor: {manifest} has a [project] table \
         that doesn't list {field} in dynamic"
    ))
    .at(file, Some(line as u64))
}

fn computed(path: &str, key: &str, line: usize) -> Diagnostic {
    Diagnostic::new(format!(
        "{path} passes {key} to setup() as a value it computes (line {line}), so the dependencies it declares aren't read: \
         this extractor reads setup.py without running it, and reads only a list of string literals"
    ))
    .at(path, Some(line as u64))
}

fn splatted(path: &str, key: &str, line: usize) -> Diagnostic {
    Diagnostic::new(format!(
        "{path} passes setup() keyword arguments with ** (line {line}), so any {key} among them isn't read: this \
         extractor reads setup.py without running it"
    ))
    .at(path, Some(line as u64))
}

/// A requirement line without its comment: a `#` at its start, or after whitespace (a URL's `#egg=` fragment stays).
pub(super) fn without_comment(text: &str) -> &str {
    let text = text.trim();
    if text.starts_with('#') {
        return "";
    }
    match text.find(" #").or_else(|| text.find("\t#")) {
        Some(at) => text[..at].trim_end(),
        None => text,
    }
}
