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
fn setuptools_ships_only_the_subpackages_it_finds_or_lists() {
    let tree = files(&[
        "src/acme/__init__.py",
        "src/acme/core.py",
        "src/acme/experimental/__init__.py",
        "src/acme/experimental/beta/__init__.py",
        "src/acme/client/__init__.py",
        "src/acme/data/notes.py",
    ]);
    let found = |setuptools: Value| -> Vec<(String, Vec<String>)> {
        locate(
            Some(&json!({"project": {"name": "acme"}, "tool": {"setuptools": setuptools}})),
            &[],
            "",
            &tree,
        )
        .into_iter()
        .map(|package| (package.name, package.excluded))
        .collect()
    };
    assert_eq!(
        found(json!({"packages": {"find": {"where": ["src"], "include": ["acme*"], "exclude": ["acme.experimental*"]}}})),
        [(
            "acme".to_owned(),
            vec!["acme.experimental".to_owned(), "acme.experimental.beta".to_owned()]
        )]
    );
    assert_eq!(
        found(json!({"packages": ["acme", "acme.client"], "package-dir": {"": "src"}})),
        [(
            "acme".to_owned(),
            vec!["acme.experimental".to_owned(), "acme.experimental.beta".to_owned()]
        )]
    );
    // Without a parent package, a directory of modules isn't one.
    assert_eq!(
        every_package("src", &tree),
        ["acme", "acme.client", "acme.experimental", "acme.experimental.beta"]
    );
}

#[test]
fn setuptools_patterns_match_like_fnmatch_stars() {
    assert!(wildcard("acme*", "acme_ledger"));
    assert!(wildcard("*", "anything"));
    assert!(wildcard("a*c*e", "acme"));
    assert!(!wildcard("acme", "acme_ledger"));
    assert!(!wildcard("tests*", "acme"));
}
