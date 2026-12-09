//! The fixture is synthetic data tables, in the form rewrite-maven-plugin's
//! `dryRun -Drewrite.exportDatatables=true` exports them, for an invented
//! project's JUnit 4 to JUnit 5 migration (see
//! `tests/fixtures/junit5-migration/README.md`).
//! Regenerate the golden extractions with
//! `PROJECTIONS_UPDATE_GOLDEN=1 cargo test -p projections-extractor-openrewrite-data-tables`.

use projections_extractor_openrewrite_data_tables::collect;
use projections_extractor_sdk::repository_files;
use projections_extractor_sdk::testing::{self, golden};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn fixture(side: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/junit5-migration")
        .join(side)
        .canonicalize()
        .unwrap()
}

fn extract_at(root: &Path, inputs: Value) -> anyhow::Result<Value> {
    let files = repository_files(root).unwrap();
    let definition = json!({"id": "openrewrite", "extractor": "openrewrite-data-tables", "inputs": inputs});
    testing::extract(&testing::context(root, definition).with_files(files), collect)
}

fn extract(side: &str, inputs: Value) -> Value {
    extract_at(&fixture(side), inputs).unwrap()
}

fn ids(items: &Value, kind: &str) -> Vec<String> {
    items
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["kind"] == kind)
        .map(|item| item["id"].as_str().unwrap().to_owned())
        .collect()
}

fn edge<'a>(extraction: &'a Value, kind: &str, from: &str, to: &str) -> Option<&'a Value> {
    extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == kind && r["from"] == from && r["to"] == to)
}

const MODULE: &str = "module:larkspur-core";
const PROJECT: &str = "project:Larkspur%20Core";
const CACHE: &str = "source:larkspur-core%2Fsrc%2Ftest%2Fjava%2Fcom%2Fexample%2Flarkspur%2Fforecast%2FForecastCacheTest.java";
const PARSER: &str = "source:larkspur-core%2Fsrc%2Ftest%2Fjava%2Fcom%2Fexample%2Flarkspur%2Fsensor%2FSensorReadingParserTest.java";

#[test]
fn shows_the_junit_4_packages_and_artifact_replaced_by_junit_5() {
    let fixtures = fixture("before").parent().unwrap().to_owned();
    let before = extract("before", json!({"tables": "rewrite"}));
    let after = extract("after", json!({"tables": "rewrite"}));
    golden(&fixtures.join("before.expected.json"), &before);
    golden(&fixtures.join("after.expected.json"), &after);

    let packages = |extraction: &Value| ids(&extraction["entities"], "package");
    assert!(packages(&before).contains(&"package:org.junit".to_owned()));
    assert!(packages(&before).contains(&"package:org.junit.rules".to_owned()));
    for gone in ["package:org.junit", "package:org.junit.rules"] {
        assert!(!packages(&after).contains(&gone.to_owned()), "{gone} is still used");
    }
    assert!(packages(&after).contains(&"package:org.junit.jupiter.api".to_owned()));

    let uses = edge(&before, "uses", CACHE, "package:org.junit").unwrap();
    assert_eq!(uses["data"]["types"], json!(["Assert", "Rule", "Test"]));
    let rules = edge(&before, "uses", CACHE, "package:org.junit.rules").unwrap();
    assert_eq!(rules["data"]["types"], json!(["TemporaryFolder", "TemporaryFolder.Builder"]));
    // Statically imported calls are attributed to the type that declares them.
    let uses = edge(&after, "uses", CACHE, "package:org.junit.jupiter.api").unwrap();
    assert!(
        uses["data"]["members"]
            .as_array()
            .unwrap()
            .contains(&json!("Assertions.assertFalse"))
    );
    // The Parameterized runner gives way to junit-jupiter-params.
    assert!(edge(&before, "uses", PARSER, "package:org.junit.runners").is_some());
    assert!(edge(&after, "uses", PARSER, "package:org.junit.jupiter.params").is_some());

    // The build project is placed in the only module, and depends on the artifacts.
    assert!(edge(&before, "contains", MODULE, PROJECT).is_some());
    let junit4 = edge(&before, "depends-on", PROJECT, "artifact:junit:junit").unwrap();
    assert_eq!(junit4["data"], json!({"scope": "test", "version": "4.13.2"}));
    assert!(edge(&after, "depends-on", PROJECT, "artifact:junit:junit").is_none());
    assert!(edge(&after, "depends-on", PROJECT, "artifact:org.junit.jupiter:junit-jupiter-api").is_some());
    let mockito = edge(&after, "depends-on", PROJECT, "artifact:org.mockito:mockito-core").unwrap();
    assert_eq!(mockito["data"]["version"], "5.11.0");
    assert_eq!(after["metadata"]["missingTables"], json!([]));
}

#[test]
fn type_detail_draws_types_inside_their_packages() {
    let extraction = extract("before", json!({"tables": "rewrite", "detail": "type", "packages": ["org.junit"]}));
    let builder = "type:org.junit.rules.TemporaryFolder%24Builder";
    assert!(edge(&extraction, "contains", "package:org.junit.rules", builder).is_some());
    let uses = edge(&extraction, "uses", CACHE, "type:org.junit.Assert").unwrap();
    assert!(uses["data"]["members"].as_array().unwrap().contains(&json!("assertEquals")));
    assert!(!ids(&extraction["entities"], "package").contains(&"package:org.mockito".to_owned()));
}

#[test]
fn finds_the_tables_directory_when_inputs_name_none() {
    assert_eq!(extract("before", json!({})), extract("before", json!({"tables": "rewrite"})));
}

fn scratch(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("projections-openrewrite-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(directory.join("tables")).unwrap();
    directory
}

#[test]
fn reads_display_name_headers_and_maps_named_projects() {
    let root = scratch("display");
    fs::write(
        root.join("tables/TypeUses.csv"),
        "Source file,Source,Concrete type\ncore/src/main/java/a/Clock.java,Instant,java.time.Instant\napp/src/main/java/b/App.java,Clock,java.time.Clock\n",
    )
    .unwrap();
    fs::write(
        root.join("tables/DependenciesInUse.csv"),
        "Project name,Source set,Group,Artifact,Version,Dated snapshot version,Scope,Count\nClock Core,main,org.slf4j,slf4j-api,2.0.17,2.0.17,compile,1\n",
    )
    .unwrap();
    let extraction = extract_at(&root, json!({"tables": "tables", "projects": {"Clock Core": "core"}})).unwrap();
    assert!(edge(&extraction, "contains", "module:core", "project:Clock%20Core").is_some());
    assert!(
        edge(
            &extraction,
            "uses",
            "source:core%2Fsrc%2Fmain%2Fjava%2Fa%2FClock.java",
            "package:java.time"
        )
        .is_some()
    );
    assert_eq!(
        extraction["metadata"]["missingTables"],
        json!(["org.openrewrite.java.table.MethodCalls"])
    );
    // Without the mapping, a project that names none of the modules is drawn on its own and reported.
    let extraction = extract_at(&root, json!({"tables": "tables"})).unwrap();
    assert_eq!(extraction["metadata"]["unplacedProjects"], json!(["Clock Core"]));
    // Without inputs.tables, files named after a table's simple name are found too.
    assert_eq!(extract_at(&root, json!({})).unwrap(), extraction);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_nested_project_reads_tables_outside_it() {
    let root = scratch("nested");
    fs::create_dir_all(root.join("app/src/main/java/a")).unwrap();
    fs::write(root.join("app/src/main/java/a/App.java"), "").unwrap();
    fs::write(
        root.join("tables/TypeUses.csv"),
        "sourceFile,code,concreteType\napp/src/main/java/a/App.java,Instant,java.time.Instant\n",
    )
    .unwrap();
    let extract = |inputs: Value| {
        let definition = json!({"id": "openrewrite", "extractor": "openrewrite-data-tables", "inputs": inputs});
        let mut request = testing::request(&root, definition, false);
        request["repository"]["project"] = json!("app");
        let cx = projections_extractor_sdk::Context::new("openrewrite-data-tables", request)
            .unwrap()
            .with_files(repository_files(&root).unwrap());
        collect(&cx).unwrap()
    };
    // Source paths are the repository's, as OpenRewrite writes them, so the project's own are rebased onto it.
    let extraction = extract(json!({"tables": "../tables"}));
    assert_eq!(extract(json!({"tables": "../tables", "root": ".."})), extraction);
    // `root` reads paths that start elsewhere: here, `app/...` as the project's own `app` directory.
    let own = extract(json!({"tables": "../tables", "root": "."}));
    assert!(ids(&own["entities"], "module").contains(&"module:app".to_owned()));
    assert_eq!(
        extraction["metadata"]["tables"],
        json!([{"table": "org.openrewrite.java.table.TypeUses", "path": "../tables/TypeUses.csv"}])
    );
    assert!(ids(&extraction["entities"], "package").contains(&"package:java.time".to_owned()));
    let source = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entity| entity["kind"] == "source")
        .unwrap();
    assert_eq!(source["id"], "source:src%2Fmain%2Fjava%2Fa%2FApp.java");
    assert_eq!(source["evidence"], json!([{"kind": "file", "source": "src/main/java/a/App.java"}]));
    assert!(ids(&extraction["entities"], "module").contains(&"module:.".to_owned()));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_revision_without_the_tables_is_empty_and_a_wrong_table_fails_naming_it() {
    let root = scratch("errors");
    fs::write(root.join("tables/.keep"), "").unwrap();
    let definition = json!({"id": "openrewrite", "extractor": "openrewrite-data-tables", "inputs": {"tables": "absent"}});
    let cx = testing::context(&root, definition).with_files(repository_files(&root).unwrap());
    let extraction = collect(&cx).unwrap();
    assert_eq!(extraction["entities"], json!([]));
    assert_eq!(cx.missing_inputs(), ["absent"]);

    let error = extract_at(&root, json!({"tables": "tables"})).unwrap_err().to_string();
    assert!(error.contains("is an OpenRewrite data table this extractor reads"), "{error}");

    fs::write(
        root.join("tables/org.openrewrite.java.table.TypeUses.csv"),
        "# @name org.openrewrite.java.table.TypeUses\nsourceFile,type\na/src/main/java/A.java,java.util.List\n",
    )
    .unwrap();
    let error = format!("{:#}", extract_at(&root, json!({"tables": "tables"})).unwrap_err());
    assert!(error.contains("tables/org.openrewrite.java.table.TypeUses.csv"), "{error}");
    assert!(error.contains("no `concreteType` (or `Concrete type`) column"), "{error}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn found_tables_come_from_the_newest_of_several_runs() {
    let root = scratch("runs");
    let runs = root.join("target/rewrite/datatables");
    let table = |run: &str, concrete: &str| {
        fs::create_dir_all(runs.join(run)).unwrap();
        fs::write(
            runs.join(run).join("org.openrewrite.java.table.TypeUses.csv"),
            format!("sourceFile,code,concreteType\na/src/main/java/A.java,X,{concrete}\n"),
        )
        .unwrap();
    };
    table("2026-12-04_09-59-59-999", "org.junit.Assert");
    table("2026-12-04_10-00-00-001", "org.junit.jupiter.api.Assertions");
    table("2026-12-04_10-00-00", "org.junit.Before");
    let extraction = extract_at(&root, json!({})).unwrap();
    assert_eq!(
        extraction["metadata"]["tables"][0]["path"],
        "target/rewrite/datatables/2026-12-04_10-00-00-001/org.openrewrite.java.table.TypeUses.csv"
    );
    assert_eq!(ids(&extraction["entities"], "package"), ["package:org.junit.jupiter.api"]);
    // Directories under different parents are ambiguous, and fail naming them.
    table("../../../tables", "org.junit.Test");
    let error = extract_at(&root, json!({})).unwrap_err().to_string();
    assert!(
        error.contains("more than one directory (")
            && error.contains("tables, target/rewrite/datatables/2026-12-04_09-59-59-999")
            && error.contains("aren't timestamped runs in the same directory: set inputs.tables"),
        "{error}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn runs_that_each_cover_other_modules_fail_naming_runpersubmodule() {
    let root = scratch("per-module");
    let runs = root.join("target/rewrite/datatables");
    let table = |run: &str, source: &str| {
        fs::create_dir_all(runs.join(run)).unwrap();
        fs::write(
            runs.join(run).join("org.openrewrite.java.table.TypeUses.csv"),
            format!("sourceFile,code,concreteType\n{source},X,org.junit.Test\n"),
        )
        .unwrap();
    };
    // runPerSubmodule: one run per module, each in the directory Maven started in.
    table("2026-12-04_10-00-00-001", "core/src/test/java/CoreTest.java");
    table("2026-12-04_10-00-05-002", "app/src/test/java/AppTest.java");
    let error = extract_at(&root, json!({})).unwrap_err().to_string();
    assert!(error.contains("cover different build modules"), "{error}");
    assert!(error.contains("2026-12-04_10-00-05-002, has no tables for core"), "{error}");
    assert!(error.contains("without runPerSubmodule"), "{error}");
    // A newest run of the whole build covers every module the older ones did, and is read alone.
    fs::write(
        runs.join("2026-12-04_10-00-05-002/org.openrewrite.java.table.TypeUses.csv"),
        "sourceFile,code,concreteType\napp/src/test/java/AppTest.java,X,org.junit.Test\ncore/src/test/java/CoreTest.java,X,org.junit.jupiter.api.Test\n",
    )
    .unwrap();
    let extraction = extract_at(&root, json!({})).unwrap();
    assert_eq!(ids(&extraction["entities"], "module"), ["module:app", "module:core"]);
    fs::remove_dir_all(root).unwrap();
}

/// Extracts the project `project` of the repository at `root`, with `inputs`.
fn extract_project(root: &Path, project: &str, inputs: Value) -> anyhow::Result<Value> {
    let definition = json!({"id": "openrewrite", "extractor": "openrewrite-data-tables", "inputs": inputs});
    let mut request = testing::request(root, definition, false);
    request["repository"]["project"] = json!(project);
    let cx = projections_extractor_sdk::Context::new("openrewrite-data-tables", request)?.with_files(repository_files(root).unwrap());
    collect(&cx)
}

#[test]
fn per_module_runs_are_found_by_their_projects_and_by_modules_in_a_nested_project() {
    let root = scratch("per-module-nested");
    let write = |path: &str, text: &str| {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    // Dependencies only: each run names its own module's build project.
    let runs = "target/rewrite/datatables";
    let dependencies =
        |project: &str| format!("projectName,sourceSet,groupId,artifactId,version,scope\n{project},main,junit,junit,4.13.2,test\n");
    write(
        &format!("{runs}/2026-12-04_10-00-00-001/org.openrewrite.maven.table.DependenciesInUse.csv"),
        &dependencies("core"),
    );
    write(
        &format!("{runs}/2026-12-04_10-00-05-002/org.openrewrite.maven.table.DependenciesInUse.csv"),
        &dependencies("app"),
    );
    let error = extract_at(&root, json!({})).unwrap_err().to_string();
    assert!(error.contains("has no tables for project core"), "{error}");

    // A definition in `src/`, whose modules' paths all start `src/` from the repository's root.
    let runs = "src/target/rewrite/datatables";
    let uses = |source: &str| format!("sourceFile,code,concreteType\n{source},X,org.junit.Test\n");
    write(
        &format!("{runs}/2026-12-04_10-00-00-001/TypeUses.csv"),
        &uses("src/core/src/test/java/CoreTest.java"),
    );
    write(
        &format!("{runs}/2026-12-04_10-00-05-002/TypeUses.csv"),
        &uses("src/app/src/test/java/AppTest.java"),
    );
    let error = extract_project(&root, "src", json!({})).unwrap_err().to_string();
    assert!(error.contains("has no tables for core"), "{error}");

    // The newest run's own malformed table reports itself, not the runs' coverage.
    write(
        &format!("{runs}/2026-12-04_10-00-05-002/TypeUses.csv"),
        "sourceFile,code\nsrc/app/src/test/java/AppTest.java,X\n",
    );
    let error = format!("{:#}", extract_project(&root, "src", json!({})).unwrap_err());
    assert!(error.contains("no `concreteType` (or `Concrete type`) column"), "{error}");
    fs::remove_dir_all(root).unwrap();
}
