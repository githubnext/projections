use super::*;
use projections_extractor_sdk::testing::{self, golden};
use projections_extractor_sdk::{normalize_extraction, repository_files, spawn_bounded};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").canonicalize().unwrap()
}

/// What the runner gives the extractor for `inputs` examining `root`: its files, this machine's `PATH` and tools that
/// run, so the helper runs with this machine's Python 3, as an extraction runs it.
fn context(root: &Path, inputs: Value) -> Context {
    let definition = json!({"id": "api", "extractor": ID, "inputs": inputs});
    let path = std::env::var("PATH").unwrap_or_default();
    testing::context(root, definition)
        .with_files(repository_files(root).unwrap())
        .with_environment(BTreeMap::from([("PATH".to_owned(), path)]))
        .with_tools(|call| spawn_bounded(call.argv, call.cwd, call.stdin, call.environment, call.max_stdout))
}

fn extract(root: &Path, inputs: Value) -> Result<Value> {
    testing::extract(&context(root, inputs), collect)
}

fn entity<'a>(extraction: &'a Value, id: &str) -> &'a Value {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entity| entity["id"] == id)
        .unwrap_or_else(|| panic!("no entity {id}"))
}

fn ids(extraction: &Value) -> Vec<&str> {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entity| entity["id"].as_str().unwrap())
        .collect()
}

/// The api renderer's Python scenario is these two revisions of the src-layout package, as the runner normalizes them.
#[test]
fn the_api_renderer_scenario_is_this_extractors_output() {
    let renderer = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../renderers/api/fixtures");
    for (revision, name) in [("v1", "python-before.json"), ("v2", "python-after.json")] {
        let extraction = normalize_extraction(&extract(&fixtures().join("ledgerkit").join(revision), json!({})).unwrap()).unwrap();
        golden(&renderer.join(name), &extraction);
    }
}

#[test]
fn a_flat_layout_package_matches_its_golden_extraction() {
    let extraction = normalize_extraction(&extract(&fixtures().join("tinyconf"), json!({})).unwrap()).unwrap();
    golden(&fixtures().join("tinyconf.expected.json"), &extraction);
}

#[test]
fn a_src_layout_package_publishes_its_reexports_and_its_public_modules() {
    let extraction = extract(&fixtures().join("ledgerkit/v2"), json!({})).unwrap();
    assert_eq!(extraction["presence"], "present");
    assert_eq!(
        extraction["metadata"]["packages"],
        json!([{"name": "ledgerkit", "path": "src/ledgerkit", "foundBy": "project.name"}])
    );
    let ids = ids(&extraction);
    // The package re-exports what it imports from its own submodules (`from ._core import open_ledger`) and its star
    // import's names, each written once at its shortest public path.
    for id in [
        "python:ledgerkit.Ledger",
        "python:ledgerkit.open_ledger",
        "python:ledgerkit.LedgerError",
        "python:ledgerkit.Amount",
    ] {
        assert!(ids.contains(&id), "{id} in {ids:?}");
    }
    assert_eq!(
        entity(&extraction, "python:ledgerkit.Entry")["data"]["contract"]["native"]["paths"],
        json!(["ledgerkit.Entry", "ledgerkit.entries.Entry"])
    );
    // `__all__` decides a module's names: `unlisted` is left out, and `EntryId` stays at the module that lists it.
    assert!(!ids.iter().any(|id| id.ends_with(".unlisted")));
    assert!(ids.contains(&"python:ledgerkit.entries.EntryId"));
    // Private modules, private names, `__future__` imports, module aliases and test packages aren't API.
    for absent in ["_core", "_checksum", "_rebalance", "tests", "__version__"] {
        assert!(!ids.iter().any(|id| id.contains(absent)), "{absent} in {ids:?}");
    }
    for absent in [
        "python:ledgerkit.annotations",
        "python:ledgerkit.t",
        "python:ledgerkit.formats.csv.t",
    ] {
        assert!(!ids.contains(&absent), "{absent} in {ids:?}");
    }
    // Evidence names the defining file, relative to the project.
    assert_eq!(
        entity(&extraction, "python:ledgerkit.Ledger")["evidence"][0],
        json!({"kind": "source", "source": "src/ledgerkit/_core.py", "location": {"line": 21}})
    );
}

#[test]
fn signatures_write_every_kind_of_parameter() {
    let extraction = extract(&fixtures().join("ledgerkit/v2"), json!({})).unwrap();
    let init = &entity(&extraction, "python:ledgerkit.Ledger.__init__")["data"];
    assert_eq!(
        init["signature"],
        "def __init__(self, name: str, /, *, strict: bool = False) -> None"
    );
    assert_eq!(init["contract"]["declaration"], "constructor");
    assert_eq!(
        init["contract"]["native"]["parameterKinds"],
        json!([["positional-only", "keyword-only"]])
    );
    let open = &entity(&extraction, "python:ledgerkit.open_ledger")["data"];
    assert_eq!(
        open["signature"],
        "def open_ledger(path: str, mode: t.Literal['r', 'w'] = 'r', *readers: str, **options: t.Any) -> Ledger"
    );
    let parameters = &open["contract"]["signatures"][0]["parameters"];
    assert_eq!(parameters[1]["default"], "'r'");
    assert_eq!(
        (&parameters[2]["variadic"], &parameters[3]["name"]),
        (&json!(true), &json!("options"))
    );
    // Overloads are what callers see; the implementation behind them isn't.
    let post = &entity(&extraction, "python:ledgerkit.Ledger.post")["data"];
    assert_eq!(
        post["signature"],
        "def post(self, entry: Entry) -> None\ndef post(self, amount: Amount, memo: str = ...) -> None"
    );
    assert_eq!(post["contract"]["signatures"].as_array().unwrap().len(), 2);
    let sync = &entity(&extraction, "python:ledgerkit.Ledger.sync")["data"];
    assert_eq!(sync["signature"], "async def sync(self, *, timeout: float | None = None) -> int");
    assert_eq!(sync["contract"]["term"], "async method");
    let from_rows = &entity(&extraction, "python:ledgerkit.Ledger.from_rows")["data"]["contract"];
    assert_eq!(
        (&from_rows["static"], &from_rows["native"]["binding"]),
        (&json!(true), &json!("classmethod"))
    );
}

#[test]
fn classes_show_properties_dataclass_fields_enum_members_and_inherited_members() {
    let extraction = extract(&fixtures().join("ledgerkit/v2"), json!({})).unwrap();
    let balance = &entity(&extraction, "python:ledgerkit.Ledger.balance")["data"];
    assert_eq!(balance["signature"], "balance: Amount");
    assert_eq!(balance["contract"]["readonly"], true);
    assert_eq!(balance["attributes"], json!([{"name": "access", "value": "read-only"}]));
    let label = &entity(&extraction, "python:ledgerkit.Ledger.label")["data"];
    assert_eq!(label["contract"]["access"], json!({"read": "public", "write": "public"}));
    // A dataclass's generated `__init__`, with the fields after `KW_ONLY` keyword-only and `init=False` left out.
    let init = &entity(&extraction, "python:ledgerkit.Entry.__init__")["data"];
    assert_eq!(
        init["signature"],
        "def __init__(self, account: str, amount: Amount, kind: Kind = Kind.DEBIT, *, tags: list[str] = <factory>, memo: str | None = None) -> None"
    );
    assert_eq!(
        entity(&extraction, "python:ledgerkit.Entry.account")["data"]["contract"]["readonly"],
        true
    );
    assert_eq!(entity(&extraction, "python:ledgerkit.Kind")["kind"], "enum");
    assert_eq!(
        entity(&extraction, "python:ledgerkit.Kind.CREDIT")["data"]["signature"],
        "CREDIT = 'credit'"
    );
    // A private base's members are shown on the public class, which is the only place users see them.
    let close = &entity(&extraction, "python:ledgerkit.Ledger.close")["data"]["contract"];
    assert_eq!(close["native"]["inheritedFrom"], "ledgerkit._core._Closable");
    // `self.<name>` assignments in `__init__` are the instance's attributes; `ClassVar`s belong to the class.
    assert_eq!(
        entity(&extraction, "python:ledgerkit.Ledger.strict")["data"]["contract"]["term"],
        "instance attribute"
    );
    // Assigned a parameter as it is, an attribute has the parameter's type, as type checkers infer it.
    assert_eq!(
        entity(&extraction, "python:ledgerkit.Ledger.strict")["data"]["signature"],
        "strict: bool"
    );
    assert_eq!(
        entity(&extraction, "python:ledgerkit.Ledger.currency")["data"]["contract"]["static"],
        true
    );
    // A typed dictionary's keys are optional under `total=False` unless `Required`.
    assert_eq!(
        entity(&extraction, "python:ledgerkit.formats.JSONOptions.indent")["data"]["contract"]["optional"],
        true
    );
    assert!(
        entity(&extraction, "python:ledgerkit.formats.JSONOptions.encoding")["data"]["contract"]
            .get("optional")
            .is_none()
    );
}

#[test]
fn named_packages_replace_discovery_and_a_revision_without_them_is_absent() {
    let extraction = extract(&fixtures().join("ledgerkit/v2"), json!({"packages": ["ledgerkit.formats"]})).unwrap();
    let ids = ids(&extraction);
    assert!(ids.contains(&"python:ledgerkit.formats.to_csv"), "{ids:?}");
    assert!(!ids.contains(&"python:ledgerkit.Ledger"), "{ids:?}");
    let extraction = extract(&fixtures().join("ledgerkit/v2"), json!({"packages": ["missing"]})).unwrap();
    assert_eq!(extraction["presence"], "absent");
    assert_eq!(extraction["missingInputs"], json!(["src/missing"]));
    for invalid in [json!(["my-tool"]), json!([""]), json!("acme")] {
        assert!(
            extract(&fixtures().join("ledgerkit/v2"), json!({"packages": invalid})).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn a_revision_without_the_manifest_is_absent_and_runs_nothing() {
    let root = scratch();
    let extraction = testing::extract(
        &testing::context(&root, json!({"id": "api", "extractor": ID, "inputs": {"root": "lib"}})),
        collect,
    )
    .unwrap();
    assert_eq!(extraction["presence"], "absent");
    assert_eq!(extraction["missingInputs"], json!(["lib/pyproject.toml"]));
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn an_application_without_a_package_fails_and_names_the_input_that_fixes_it() {
    let root = scratch();
    fs::write(root.join(PYPROJECT), "[project]\nname = \"site\"\n").unwrap();
    fs::write(root.join("manage.py"), "print('hi')\n").unwrap();
    let error = extract(&root, json!({})).unwrap_err();
    assert!(format!("{error:#}").contains("inputs.packages"), "{error:#}");
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_module_python_cannot_parse_fails_naming_its_line() {
    let root = scratch();
    fs::write(root.join(PYPROJECT), "[project]\nname = \"broken\"\n").unwrap();
    fs::write(root.join("broken.py"), "def ok():\n    pass\n\ndef broken(:\n").unwrap();
    let error = extract(&root, json!({})).unwrap_err();
    assert!(format!("{error:#}").contains("broken.py:4"), "{error:#}");
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_computed_all_is_reported_and_the_naming_rule_applies() {
    let root = scratch();
    fs::write(root.join(PYPROJECT), "[project]\nname = \"dyn\"\n").unwrap();
    fs::write(
        root.join("dyn.py"),
        "__all__ = [name for name in ('a',)]\n\ndef a():\n    pass\n\ndef _b():\n    pass\n",
    )
    .unwrap();
    let cx = context(&root, json!({}));
    let extraction = testing::extract(&cx, collect).unwrap();
    assert_eq!(ids(&extraction), ["python:dyn", "python:dyn.a"]);
    let warnings = cx.warnings();
    assert!(warnings[0].message.contains("`__all__` is computed"), "{warnings:?}");
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn an_interpreter_inside_the_repository_is_refused() {
    assert!(!requires_trust(&json!({"python": ".venv/bin/python"})));
    let root = scratch();
    fs::write(root.join(PYPROJECT), "[project]\nname = \"acme\"\n").unwrap();
    fs::write(root.join("acme.py"), "X = 1\n").unwrap();
    for inside in [".venv/bin/python", "./python3", "tools\\python.exe"] {
        let error = extract(&root, json!({"python": inside})).unwrap_err();
        assert!(format!("{error:#}").contains("a path inside the repository"), "{inside}: {error:#}");
    }
    // A name on PATH that isn't there fails as a missing tool, after nothing ran.
    let error = extract(&root, json!({"python": "python-that-is-not-installed"})).unwrap_err();
    assert!(format!("{error:#}").contains("python-that-is-not-installed"), "{error:#}");
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn relevance_hints_follow_the_project_root() {
    assert_eq!(relevance(&json!({})), ["pyproject.toml", "**/*.py", "**/*.pyi"]);
    assert_eq!(
        relevance(&json!({"root": "sdk/python"})),
        ["sdk/python/pyproject.toml", "sdk/python/**/*.py", "sdk/python/**/*.pyi"]
    );
}

#[test]
fn the_helper_imports_only_the_standard_library_and_itself() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join(HELPER_DIRECTORY);
    let mut modules: Vec<String> = fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter_map(|name| name.strip_suffix(".py").map(str::to_owned))
        .collect();
    modules.sort();
    for module in &modules {
        let source = fs::read_to_string(directory.join(format!("{module}.py"))).unwrap();
        for line in source
            .lines()
            .filter(|line| line.starts_with("import ") || line.starts_with("from "))
        {
            let imported = line.split_whitespace().nth(1).unwrap();
            assert!(
                HELPER_STANDARD_LIBRARY.contains(&imported) || modules.iter().any(|module| module == imported),
                "{module}.py imports {imported}"
            );
        }
    }
}

/// The standard library modules the helper may import.
const HELPER_STANDARD_LIBRARY: [&str; 5] = ["__future__", "ast", "json", "os", "sys"];

fn scratch() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../target/python-public-api-unit-tests")
        .join(format!(
            "{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    projections_extractor_sdk::canonical(&root).unwrap()
}
