//! Every built-in extractor reports its subject's `presence` on every path: absent
//! at a revision without what its inputs name, present for the repository-wide
//! ones, and in every golden extraction its own tests keep.

use projections_extractor_catalog::{IDS, collect};
use projections_extractor_sdk::testing::{Process, Runner};
use projections_extractor_sdk::{Output, normalize_extraction};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[test]
fn review_selected_prisma_schema_can_read_adjacent_and_fallback_contracts() {
    use projections_extractor_catalog::scope;
    use projections_extractor_sdk::{Context, repository_files, testing};

    let inputs = json!({"schema": "prisma/custom.prisma"});
    for contract_path in ["prisma/custom.json", "other/contract.json"] {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("prisma")).unwrap();
        fs::write(root.path().join("prisma/custom.prisma"), "// use prisma-8\n").unwrap();
        let path = root.path().join(contract_path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            path,
            json!({"formatVersion": 1, "targetFamily": "sql", "target": "postgres",
            "storage": {"namespaces": {"public": {"entries": {"table": {
                "users": {"columns": {"id": {"codecId": "pg/int4@1", "dataType": "pg/int4", "nullable": false}}}
            }}}}}})
            .to_string(),
        )
        .unwrap();
        let definition = json!({"id": "database", "extractor": "prisma-schema", "inputs": inputs});
        let mut request = testing::request(root.path(), definition, false);
        if let Some(paths) = scope("prisma-schema", &inputs) {
            request["repository"]["scope"] = json!(paths);
        }
        // The revision's files, listed as the runner lists them, for the Node helper the built-in runs.
        let listing = tempfile::NamedTempFile::new().unwrap();
        fs::write(listing.path(), json!(repository_files(root.path()).unwrap()).to_string()).unwrap();
        request["repository"]["files"] = json!({"file": listing.path()});
        let cx = Context::new("prisma-schema", request)
            .unwrap()
            .with_files(repository_files(root.path()).unwrap());
        let extraction = collect("prisma-schema", &cx).map_err(|error| format!("{error:#}")).unwrap();
        assert!(!extraction["entities"].as_array().unwrap().is_empty(), "{contract_path}");
    }
    assert_eq!(
        scope("prisma-schema", &json!({"snapshot": "snapshot.json"})),
        Some(vec!["snapshot.json".into()])
    );
}

/// `prisma-schema` through the Node helper, as the runner gives it a nested project: the project's checkout is the
/// helper's, and the repository's is where a hoisted Prisma is found.
fn nested_prisma(files: &[(&str, &str)], inputs: Value) -> Value {
    use projections_extractor_sdk::{Context, repository_files, testing};
    let root = tempfile::tempdir().unwrap();
    let installed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/prisma");
    for file in ["package.json", "build/prisma_schema_build_bg.wasm"] {
        let to = root.path().join("node_modules/prisma").join(file);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(installed.join(file), &to).unwrap();
    }
    for (path, text) in files {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let listed: Vec<String> = repository_files(root.path())
        .unwrap()
        .into_iter()
        .filter(|file| !file.starts_with("node_modules/"))
        .collect();
    let listing = tempfile::NamedTempFile::new().unwrap();
    fs::write(listing.path(), json!(listed).to_string()).unwrap();
    let definition = json!({"id": "database", "extractor": "prisma-schema", "inputs": inputs});
    let mut request = testing::request(root.path(), definition, false);
    request["repository"]["project"] = json!("apps/api");
    request["repository"]["files"] = json!({"file": listing.path()});
    let cx = Context::new("prisma-schema", request).unwrap().with_files(listed);
    collect("prisma-schema", &cx).map_err(|error| format!("{error:#}")).unwrap()
}

#[test]
fn a_nested_project_reads_a_hoisted_prisma_and_its_data_as_written() {
    // A Prisma 5–7 schema in apps/api, with Prisma installed at the repository's root.
    let schema = nested_prisma(
        &[("apps/api/schema.prisma", "model User {\n  id Int @id\n}\n")],
        json!({"schema": "schema.prisma"}),
    );
    let tables: Vec<&str> = schema["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| entity["kind"] == "table")
        .map(|entity| entity["label"].as_str().unwrap())
        .collect();
    assert_eq!(tables, ["User"], "{schema}");
    // A Prisma 8 JSON default that looks like an exact number stays the object it is.
    let contract = json!({"formatVersion": 1, "targetFamily": "sql", "target": "postgres",
    "storage": {"namespaces": {"public": {"entries": {"table": {"settings": {"columns": {
        "id": {"codecId": "pg/int4@1", "dataType": "pg/int4", "nullable": false},
        "limits": {"codecId": "pg/jsonb@1", "dataType": "pg/jsonb", "nullable": false,
            "default": {"kind": "literal", "value": {"exactNumber": "12"}}}
    }}}}}}}});
    let written = nested_prisma(
        &[
            ("apps/api/prisma/schema.prisma", "// use prisma-8\n"),
            ("apps/api/prisma/schema.json", &contract.to_string()),
        ],
        json!({"schema": "prisma/schema.prisma"}),
    );
    let limits = written["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entity| entity["kind"] == "column" && entity["label"] == "limits")
        .unwrap_or_else(|| panic!("{written}"));
    assert_eq!(limits["data"]["default"], json!({"exactNumber": "12"}), "{limits}");
}

#[test]
fn an_untrusted_copy_of_a_revision_reads_prisma_from_the_checkout_it_borrows() {
    use projections_extractor_sdk::{Context, repository_files, testing};
    // A materialized copy of the revision, and the user's checkout where its packages are installed.
    let copy = tempfile::tempdir().unwrap();
    let checkout = tempfile::tempdir().unwrap();
    fs::write(copy.path().join("schema.prisma"), "model User {\n  id Int @id\n}\n").unwrap();
    let installed = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/prisma");
    for file in ["package.json", "build/prisma_schema_build_bg.wasm"] {
        let to = checkout.path().join("node_modules/prisma").join(file);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(installed.join(file), &to).unwrap();
    }
    let files = repository_files(copy.path()).unwrap();
    let listing = tempfile::NamedTempFile::new().unwrap();
    fs::write(listing.path(), json!(files).to_string()).unwrap();
    let definition = json!({"id": "database", "extractor": "prisma-schema", "inputs": {}});
    let mut request = testing::request(copy.path(), definition, false);
    request["repository"]["mode"] = json!("materialized");
    request["repository"]["checkout"] = json!(checkout.path());
    request["repository"]["files"] = json!({"file": listing.path()});
    let cx = Context::new("prisma-schema", request).unwrap().with_files(files);
    let extraction = collect("prisma-schema", &cx).map_err(|error| format!("{error:#}")).unwrap();
    assert!(
        extraction["entities"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entity| entity["label"] == "User"),
        "{extraction}"
    );
}

/// Inputs naming what an empty revision lacks, and the presence expected there.
fn cases() -> Vec<(&'static str, Value, &'static str)> {
    vec![
        ("workspace-dependencies", json!({}), "absent"),
        ("repository-map", json!({}), "present"),
        ("typescript-public-api", json!({"tsconfig": "tsconfig.json"}), "absent"),
        ("effect-di", json!({"tsconfig": "tsconfig.json"}), "absent"),
        ("rust-public-api", json!({"rustdocJson": "target/doc/api.json"}), "absent"),
        ("go-public-api", json!({"module": "services/ledger"}), "absent"),
        ("go-request-flows", json!({"module": "services/api"}), "absent"),
        ("swift-public-api", json!({"symbolGraphPath": "graphs"}), "absent"),
        ("python-public-api", json!({}), "absent"),
        ("php-public-api", json!({}), "absent"),
        ("cargo-dependencies", json!({}), "absent"),
        ("swift-package-dependencies", json!({}), "absent"),
        ("xcode-modules", json!({}), "absent"),
        ("nuget-dependencies", json!({}), "absent"),
        ("python-dependencies", json!({}), "absent"),
        ("bundler-dependencies", json!({}), "absent"),
        ("go-dependencies", json!({}), "absent"),
        ("mix-dependencies", json!({}), "absent"),
        ("composer-dependencies", json!({}), "absent"),
        ("terraform-infrastructure", json!({"planJsonPath": "plan.json"}), "absent"),
        ("terraform-modules", json!({}), "present"),
        ("azure-what-if", json!({"whatIfJsonPath": "what-if.json"}), "absent"),
        ("kubernetes-resources", json!({}), "absent"),
        ("aspire-app-model", json!({}), "absent"),
        ("github-actions-jobs", json!({"workflowPath": ".github/workflows/ci.yml"}), "absent"),
        ("github-agentic-workflows", json!({}), "absent"),
        ("tetragon-policies", json!({}), "absent"),
        ("dotnet-public-api", json!({"snapshot": "api.json"}), "absent"),
        ("dotnet-di", json!({"snapshot": "di.json"}), "absent"),
        ("nestjs-di", json!({"entry": "src/main.ts"}), "absent"),
        ("spring-di", json!({"project": "services/api"}), "absent"),
        ("openrewrite-data-tables", json!({"tables": "rewrite"}), "absent"),
        ("efcore-schema", json!({"snapshot": "model.json"}), "absent"),
        ("django-migrations", json!({}), "absent"),
        ("django-schema", json!({"snapshot": "schema.json"}), "absent"),
        ("code-statistics", json!({}), "present"),
        ("prisma-schema", json!({}), "absent"),
        ("drizzle-schema", json!({}), "absent"),
        ("jpa-schema", json!({}), "absent"),
        // Its schema files are read by its Ruby program, which this test's stand-in tool doesn't run; its own output test
        // pins their absence.
        ("rails-schema", json!({"snapshot": "schema.json"}), "absent"),
        // Its routes files are read by its Ruby program, which this test's stand-in tool doesn't run
        // (`PROGRAM_READ`); its own output test pins their absence.
        ("rails-routes", json!({}), "absent"),
        ("ecto-schema", json!({}), "absent"),
        ("phoenix-routes", json!({}), "absent"),
        ("laravel-schema", json!({}), "absent"),
        ("laravel-routes", json!({}), "absent"),
        ("nestjs-routes", json!({}), "absent"),
        ("go-orm-schema", json!({}), "absent"),
        ("sql-schema", json!({}), "absent"),
        ("renderer-scenarios", json!({}), "present"),
        ("scip-file-references", json!({"index": "index.scip"}), "absent"),
        ("openapi-spec", json!({"document": "openapi.yaml"}), "absent"),
        ("graphql-schema", json!({}), "absent"),
        (
            "mcp-server",
            json!({"configuration": {"file": ".vscode/mcp.json", "server": "notes"}}),
            "absent",
        ),
        (
            "command-output",
            json!({"commands": [{"id": "version", "label": "Version", "command": ["tool", "--version"]}]}),
            "present",
        ),
    ]
}

/// The built-ins whose subject only their program reads, with the machine's runtime, which this test's stand-in tool
/// doesn't run, and that have no input read without it: their own output tests pin their absence and their invalid
/// inputs (rails-routes' `absent` and `selected-none` goldens).
const PROGRAM_READ: [&str; 1] = ["rails-routes"];

#[test]
fn every_built_in_reports_presence_at_a_revision_without_its_subject() {
    let cases = cases();
    let covered: Vec<&str> = cases.iter().map(|(id, _, _)| *id).collect();
    for id in IDS {
        assert!(covered.contains(id), "add a case for built-in {id}");
    }
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().canonicalize().unwrap();
    // A revision with only an unrelated file; a tool that runs prints a line.
    fs::write(root.join("NOTES.txt"), "nothing to describe\n").unwrap();
    let runner: Arc<Runner> = Arc::new(|_, _| {
        Ok(Output {
            stdout: "1.0\n".into(),
            stderr: String::new(),
        })
    });
    let process = Process {
        trusted: true,
        checkout: root.clone(),
        runner: Some(runner),
    };
    for (id, inputs, expected) in cases.into_iter().filter(|(id, _, _)| !PROGRAM_READ.contains(id)) {
        let cx = process.context(&root, json!({"id": "subject", "extractor": id, "inputs": inputs}));
        let extraction = collect(id, &cx)
            .and_then(|extraction| cx.finish(extraction))
            .unwrap_or_else(|error| panic!("{id}: {error:#}"));
        assert_eq!(extraction["presence"], expected, "{id}: {extraction}");
        normalize_extraction(&extraction).unwrap_or_else(|error| panic!("{id}: {error:#}"));
    }
}

fn goldens(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            goldens(&path, found);
        } else if name == "expected.json" || name.ends_with(".expected.json") {
            found.push(path);
        }
    }
}

#[test]
fn every_golden_extraction_of_a_built_in_reports_presence() {
    let extractors = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = vec![];
    for id in IDS {
        let tests = extractors.join(id).join("tests");
        if tests.is_dir() {
            goldens(&tests, &mut files);
        }
    }
    let mut extractions = 0;
    for file in &files {
        let value: Value = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
        if value.get("protocolVersion").is_none() {
            continue;
        }
        extractions += 1;
        assert!(
            matches!(value["presence"].as_str(), Some("present" | "absent")),
            "{} doesn't report presence",
            file.display()
        );
    }
    assert!(extractions >= 30, "found only {extractions} golden extractions");
}

#[test]
fn an_empty_selection_is_an_error_rather_than_an_unreported_presence() {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().canonicalize().unwrap();
    fs::write(root.join("policy.yaml"), "kind: ConfigMap\n").unwrap();
    let process = Process {
        trusted: true,
        checkout: root.clone(),
        runner: None,
    };
    for (id, inputs) in [
        ("nuget-dependencies", json!({"assetsPaths": []})),
        ("nuget-dependencies", json!({"projects": []})),
        ("phoenix-routes", json!({"router": []})),
        ("nestjs-routes", json!({"sources": []})),
        ("ecto-schema", json!({"paths": []})),
        ("go-orm-schema", json!({"paths": []})),
        ("sql-schema", json!({"schema": []})),
        ("sql-schema", json!({"migrations": []})),
        ("xcode-modules", json!({"projects": []})),
        ("tetragon-policies", json!({"paths": []})),
        ("github-agentic-workflows", json!({"paths": []})),
    ] {
        let cx = process.context(&root, json!({"id": "subject", "extractor": id, "inputs": inputs}));
        let error = collect(id, &cx).map_err(|error| format!("{error:#}")).unwrap_err();
        assert!(error.contains("at least one"), "{id} {inputs}: {error}");
    }
}
