//! Where a Python project keeps the packages it publishes: read from `pyproject.toml` the way its build backend reads
//! it, without running anything. [`locate`] applies the rules in order and keeps the first that finds a package; each
//! is a named function below. `projections explore` calls the same rules (through the catalog's `candidacy`) to tell a
//! library, which has a package to import, from an application.

use crate::constants::{PACKAGE_INIT, SOURCE_DIRECTORY, SOURCE_EXTENSION, STUB_EXTENSION};
use serde_json::Value;

/// One importable package (or single-module distribution) of the project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    /// Its import name, dotted for a subpackage: `flask`, `acme.client`.
    pub name: String,
    /// Its directory, or for a single module its file without the extension, relative to the project.
    pub path: String,
    /// Whether it is a single module (`acme.py`) rather than a directory of modules.
    pub module: bool,
    /// The rule that found it, as [`locate`] names them.
    pub found_by: &'static str,
}

/// Parses `pyproject.toml`'s text.
pub fn manifest(text: &str) -> anyhow::Result<Value> {
    use anyhow::Context as _;
    toml::from_str::<Value>(text).context("pyproject.toml is not valid TOML")
}

/// Whether the manifest declares a distribution (PEP 621's `[project]` table) rather than only configuring tools.
pub fn declares_project(manifest: &Value) -> bool {
    manifest.get("project").is_some_and(Value::is_object)
}

/// The import name a distribution's name suggests: PEP 503's normalized name with `_` for its separators
/// (`Flask-Login` imports as `flask_login`).
pub fn import_name(distribution: &str) -> String {
    let mut name = String::new();
    let mut separated = false;
    for character in distribution.trim().chars() {
        if matches!(character, '-' | '_' | '.') {
            separated = true;
            continue;
        }
        if separated && !name.is_empty() {
            name.push('_');
        }
        separated = false;
        name.extend(character.to_lowercase());
    }
    name
}

/// The packages the project in `root` (relative to the project, empty for its root) publishes, whose files are `files`
/// (sorted, relative to the project). The first rule that finds any wins:
///
/// 1. `names`, the definition's `inputs.packages`, looked up in the source roots ([`source_roots`]);
/// 2. the build backend's own configuration ([`declared_by_backend`]);
/// 3. the `[project]` name's import name, in a source root ([`named_after_project`]);
/// 4. every package directly in `src/` ([`packages_in_src`]).
pub fn locate(manifest: Option<&Value>, names: &[String], root: &str, files: &[String]) -> Vec<Package> {
    let empty = Value::Null;
    let manifest = manifest.unwrap_or(&empty);
    let roots = source_roots(manifest, root);
    if !names.is_empty() {
        return names
            .iter()
            .filter_map(|name| find_in_roots(name, &roots, files, "inputs.packages"))
            .collect();
    }
    let rules: [&dyn Fn() -> Vec<Package>; 3] = [
        &|| declared_by_backend(manifest, root, &roots, files),
        &|| named_after_project(manifest, &roots, files),
        &|| packages_in_src(root, files),
    ];
    rules.iter().map(|rule| rule()).find(|found| !found.is_empty()).unwrap_or_default()
}

/// The directories, relative to the project, where the backend looks for packages by name: the one it is configured
/// with (setuptools' `package-dir` for the root package, PDM's `package-dir`, uv's `module-root`, maturin's
/// `python-source`), else `src/` and then the project's own directory, the two layouts every backend accepts.
fn source_roots(manifest: &Value, root: &str) -> Vec<String> {
    let tool = &manifest["tool"];
    let configured = [
        tool["setuptools"]["package-dir"][""].as_str(),
        tool["pdm"]["build"]["package-dir"].as_str(),
        tool["uv"]["build-backend"]["module-root"].as_str(),
        tool["maturin"]["python-source"].as_str(),
    ];
    match configured.into_iter().flatten().next() {
        Some(directory) => vec![join(root, directory)],
        None => vec![join(root, SOURCE_DIRECTORY), join(root, "")],
    }
}

/// The packages the build backend's configuration lists, in its own terms: setuptools' `packages` or
/// `packages.find`, Hatch's wheel `packages`, Poetry's `packages`, Flit's `module`, uv's `module-name`, PDM's
/// `includes` and maturin's `module-name`.
fn declared_by_backend(manifest: &Value, root: &str, roots: &[String], files: &[String]) -> Vec<Package> {
    let tool = &manifest["tool"];
    let setuptools = &tool["setuptools"];
    if let Some(listed) = setuptools["packages"].as_array() {
        let names: Vec<&str> = listed.iter().filter_map(Value::as_str).collect();
        // setuptools lists every subpackage too: those whose parent is listed are inside it.
        return names
            .iter()
            .filter(|name| !names.iter().any(|other| name.starts_with(&format!("{other}."))))
            .filter_map(|name| {
                let mapped = setuptools["package-dir"][*name].as_str().map(|directory| join(root, directory));
                match mapped {
                    Some(path) if is_package(&path, files) => Some(package(name, path, false, "tool.setuptools.packages")),
                    _ => find_in_roots(name, roots, files, "tool.setuptools.packages"),
                }
            })
            .collect();
    }
    if let Some(find) = setuptools["packages"].get("find") {
        return found_by_setuptools(find, root, files);
    }
    let paths = |value: &Value| -> Vec<String> {
        value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    };
    let hatch = paths(&tool["hatch"]["build"]["targets"]["wheel"]["packages"]);
    if !hatch.is_empty() {
        return hatch
            .iter()
            .filter_map(|path| by_path(&join(root, path), files, "tool.hatch.build.targets.wheel.packages"))
            .collect();
    }
    if let Some(poetry) = tool["poetry"]["packages"].as_array() {
        let found: Vec<Package> = poetry
            .iter()
            .filter_map(|item| {
                let include = item["include"].as_str()?;
                // A glob includes files, not a package Python imports by name.
                (!include.contains(['*', '?', '['])).then_some(())?;
                let from = item["from"].as_str().unwrap_or_default();
                by_path(&join(&join(root, from), include), files, "tool.poetry.packages")
            })
            .collect();
        if !found.is_empty() {
            return found;
        }
    }
    let named: Vec<String> = [
        (tool["flit"]["module"]["name"].clone()),
        (tool["uv"]["build-backend"]["module-name"].clone()),
    ]
    .into_iter()
    .flat_map(|value| match value {
        Value::String(name) => vec![name],
        Value::Array(names) => names.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
        _ => vec![],
    })
    .collect();
    if !named.is_empty() {
        return named
            .iter()
            .filter_map(|name| find_in_roots(name, roots, files, "tool.flit.module or tool.uv.build-backend"))
            .collect();
    }
    let pdm = paths(&tool["pdm"]["build"]["includes"]);
    if !pdm.is_empty() {
        return pdm
            .iter()
            .filter(|path| !path.contains(['*', '?', '[']))
            .filter_map(|path| by_path(&join(root, path), files, "tool.pdm.build.includes"))
            .collect();
    }
    // maturin's `module-name` names the native module (`acme._core`); its package is the first part.
    if let Some(module) = tool["maturin"]["module-name"].as_str() {
        let top = module.split('.').next().unwrap_or(module);
        return find_in_roots(top, roots, files, "tool.maturin.module-name").into_iter().collect();
    }
    Vec::new()
}

/// setuptools' `packages.find`: the top-level packages (directories with `__init__.py`) in each `where` directory
/// (default the project's), whose names its `include` patterns match (default all) and its `exclude` ones don't.
fn found_by_setuptools(find: &Value, root: &str, files: &[String]) -> Vec<Package> {
    let patterns = |key: &str| -> Vec<String> {
        find[key]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    };
    let mut wheres = patterns("where");
    if wheres.is_empty() {
        wheres.push(String::new());
    }
    let include = patterns("include");
    let exclude = patterns("exclude");
    let mut found = Vec::new();
    for directory in wheres {
        let directory = join(root, &directory);
        for name in top_level_packages(&directory, files) {
            let included = include.is_empty() || include.iter().any(|pattern| wildcard(pattern, &name));
            if included && !exclude.iter().any(|pattern| wildcard(pattern, &name)) {
                found.push(package(&name, join(&directory, &name), false, "tool.setuptools.packages.find"));
            }
        }
    }
    found
}

/// The package or module named after the `[project]` name ([`import_name`]) in the first source root holding it.
fn named_after_project(manifest: &Value, roots: &[String], files: &[String]) -> Vec<Package> {
    let Some(name) = manifest["project"]["name"].as_str() else {
        return Vec::new();
    };
    find_in_roots(&import_name(name), roots, files, "project.name")
        .into_iter()
        .collect()
}

/// Every package (a directory with `__init__.py`) directly inside `src/`: a `src` layout holds only what it publishes.
fn packages_in_src(root: &str, files: &[String]) -> Vec<Package> {
    let directory = join(root, SOURCE_DIRECTORY);
    top_level_packages(&directory, files)
        .into_iter()
        .map(|name| package(&name, join(&directory, &name), false, "src"))
        .collect()
}

/// The package `name` (dotted for a subpackage) in the first of `roots` holding it as a package or a single module.
fn find_in_roots(name: &str, roots: &[String], files: &[String], rule: &'static str) -> Option<Package> {
    let relative = name.replace('.', "/");
    roots.iter().find_map(|root| {
        let path = join(root, &relative);
        if is_package(&path, files) {
            Some(package(name, path, false, rule))
        } else if is_module(&path, files) {
            Some(package(name, path, true, rule))
        } else {
            None
        }
    })
}

/// The package or module a backend names by its path (`src/acme`), its import name its last part.
fn by_path(path: &str, files: &[String], rule: &'static str) -> Option<Package> {
    let path = path.trim_end_matches('/');
    let path = path
        .strip_suffix(&format!(".{SOURCE_EXTENSION}"))
        .or_else(|| path.strip_suffix(&format!(".{STUB_EXTENSION}")))
        .unwrap_or(path);
    let name = path.rsplit('/').next()?;
    if is_package(path, files) || (!is_module(path, files) && has_files_under(path, files)) {
        return Some(package(name, path.to_owned(), false, rule));
    }
    is_module(path, files).then(|| package(name, path.to_owned(), true, rule))
}

fn package(name: &str, path: String, module: bool, found_by: &'static str) -> Package {
    Package {
        name: name.to_owned(),
        path,
        module,
        found_by,
    }
}

/// The names of the packages directly inside `directory`, sorted.
fn top_level_packages(directory: &str, files: &[String]) -> Vec<String> {
    let prefix = if directory.is_empty() {
        String::new()
    } else {
        format!("{directory}/")
    };
    let mut names: Vec<String> = files
        .iter()
        .filter_map(|file| file.strip_prefix(&prefix))
        .filter_map(|rest| {
            let (name, file) = rest.split_once('/')?;
            let is_init = [SOURCE_EXTENSION, STUB_EXTENSION]
                .iter()
                .any(|extension| file == format!("{PACKAGE_INIT}.{extension}"));
            (is_init && is_identifier(name)).then(|| name.to_owned())
        })
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Whether `path` is a regular package: a directory with `__init__.py` or `__init__.pyi`.
fn is_package(path: &str, files: &[String]) -> bool {
    [SOURCE_EXTENSION, STUB_EXTENSION]
        .iter()
        .any(|extension| contains(files, &join(path, &format!("{PACKAGE_INIT}.{extension}"))))
}

/// Whether `path` (without its extension) is a module file.
fn is_module(path: &str, files: &[String]) -> bool {
    !path.is_empty()
        && [SOURCE_EXTENSION, STUB_EXTENSION]
            .iter()
            .any(|extension| contains(files, &format!("{path}.{extension}")))
}

fn has_files_under(path: &str, files: &[String]) -> bool {
    let prefix = format!("{path}/");
    let start = files.partition_point(|file| file.as_str() < prefix.as_str());
    files.get(start).is_some_and(|file| file.starts_with(&prefix))
}

fn contains(files: &[String], path: &str) -> bool {
    files.binary_search_by(|file| file.as_str().cmp(path)).is_ok()
}

/// Whether `name` can be imported: a Python identifier (`my-tool` can't be).
pub fn is_identifier(name: &str) -> bool {
    let mut characters = name.chars();
    characters.next().is_some_and(|first| first == '_' || first.is_alphabetic())
        && characters.all(|character| character == '_' || character.is_alphanumeric())
}

/// `relative` inside `directory`, both relative to the project; `.` and empty mean the project itself.
fn join(directory: &str, relative: &str) -> String {
    let clean = |path: &str| -> String {
        let mut path = path.trim_end_matches('/');
        while let Some(rest) = path.strip_prefix("./") {
            path = rest;
        }
        if path == "." { String::new() } else { path.to_owned() }
    };
    let (directory, relative) = (clean(directory), clean(relative));
    match (directory.is_empty(), relative.is_empty()) {
        (true, _) => relative,
        (_, true) => directory,
        _ => format!("{directory}/{relative}"),
    }
}

/// A setuptools `find` pattern, where `*` matches any characters (`acme*`, `tests.*`).
fn wildcard(pattern: &str, name: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == name,
        Some((head, tail)) => {
            name.starts_with(head)
                && (name.len() >= head.len())
                && (0..=name.len() - head.len())
                    .any(|skip| name.is_char_boundary(head.len() + skip) && wildcard(tail, &name[head.len() + skip..]))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn files(paths: &[&str]) -> Vec<String> {
        let mut files: Vec<String> = paths.iter().map(|path| (*path).to_owned()).collect();
        files.sort();
        files
    }

    fn located(manifest: Value, paths: &[&str]) -> Vec<(String, String, bool, &'static str)> {
        locate(Some(&manifest), &[], "", &files(paths))
            .into_iter()
            .map(|package| (package.name, package.path, package.module, package.found_by))
            .collect()
    }

    #[test]
    fn a_distribution_name_imports_as_its_normalized_name() {
        assert_eq!(import_name("Flask-Login"), "flask_login");
        assert_eq!(import_name("zope.interface"), "zope_interface");
        assert_eq!(import_name("acme__ledger"), "acme_ledger");
    }

    #[test]
    fn the_project_name_is_found_in_a_src_layout_then_a_flat_one() {
        let manifest = json!({"project": {"name": "Acme-Ledger"}});
        assert_eq!(
            located(manifest.clone(), &["src/acme_ledger/__init__.py", "acme_ledger/__init__.py"]),
            [("acme_ledger".into(), "src/acme_ledger".into(), false, "project.name")]
        );
        assert_eq!(
            located(manifest.clone(), &["acme_ledger/__init__.py", "tests/test_ledger.py"]),
            [("acme_ledger".into(), "acme_ledger".into(), false, "project.name")]
        );
        // A distribution of one module.
        assert_eq!(
            located(manifest, &["acme_ledger.py"]),
            [("acme_ledger".into(), "acme_ledger".into(), true, "project.name")]
        );
    }

    #[test]
    fn the_backends_configuration_wins_over_the_name() {
        let tree = [
            "src/acme/__init__.py",
            "src/acme/core.py",
            "lib/other/__init__.py",
            "src/acme_ledger/__init__.py",
        ];
        let named = |tool: Value| json!({"project": {"name": "acme-ledger"}, "tool": tool});
        assert_eq!(
            located(
                named(json!({"hatch": {"build": {"targets": {"wheel": {"packages": ["src/acme"]}}}}})),
                &tree
            ),
            [("acme".into(), "src/acme".into(), false, "tool.hatch.build.targets.wheel.packages")]
        );
        assert_eq!(
            located(named(json!({"poetry": {"packages": [{"include": "acme", "from": "src"}]}})), &tree)[0].1,
            "src/acme"
        );
        assert_eq!(
            located(named(json!({"flit": {"module": {"name": "acme"}}})), &tree)[0].1,
            "src/acme"
        );
        assert_eq!(
            located(
                named(json!({"uv": {"build-backend": {"module-name": "other", "module-root": "lib"}}})),
                &tree
            )[0]
            .1,
            "lib/other"
        );
        // setuptools lists subpackages too; package-dir moves the root package's directory.
        assert_eq!(
            located(
                named(json!({"setuptools": {"packages": ["acme", "acme.core"], "package-dir": {"": "src"}}})),
                &tree
            ),
            [("acme".into(), "src/acme".into(), false, "tool.setuptools.packages")]
        );
        assert_eq!(
            located(
                named(json!({"setuptools": {"packages": {"find": {"where": ["src"], "include": ["acme*"], "exclude": ["acme_*"]}}}})),
                &tree
            ),
            [("acme".into(), "src/acme".into(), false, "tool.setuptools.packages.find")]
        );
        assert_eq!(
            located(
                named(json!({"maturin": {"python-source": "src", "module-name": "acme._core"}})),
                &tree
            )[0]
            .1,
            "src/acme"
        );
    }

    #[test]
    fn without_a_name_every_package_in_src_is_read() {
        assert_eq!(
            located(
                json!({"project": {}}),
                &["src/beta/__init__.py", "src/alpha/__init__.pyi", "src/scripts/run.py"]
            ),
            [
                ("alpha".into(), "src/alpha".into(), false, "src"),
                ("beta".into(), "src/beta".into(), false, "src")
            ]
        );
        assert!(located(json!({"project": {"name": "site"}}), &["manage.py", "site/settings.py"]).is_empty());
    }

    #[test]
    fn named_packages_override_the_manifest_and_may_be_subpackages() {
        let tree = files(&["src/acme/__init__.py", "src/acme/client/__init__.py", "backend/__init__.py"]);
        let found = locate(
            Some(&json!({"project": {"name": "acme"}})),
            &["acme.client".into(), "missing".into()],
            "",
            &tree,
        );
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].name.as_str(), found[0].path.as_str()), ("acme.client", "src/acme/client"));
        // Within a project below the root.
        let tree = files(&["services/api/pyproject.toml", "services/api/src/api_client/__init__.py"]);
        let found = locate(Some(&json!({"project": {"name": "api-client"}})), &[], "services/api", &tree);
        assert_eq!(found[0].path, "services/api/src/api_client");
    }

    #[test]
    fn setuptools_patterns_match_like_fnmatch_stars() {
        assert!(wildcard("acme*", "acme_ledger"));
        assert!(wildcard("*", "anything"));
        assert!(wildcard("a*c*e", "acme"));
        assert!(!wildcard("acme", "acme_ledger"));
        assert!(!wildcard("tests*", "acme"));
    }
}
