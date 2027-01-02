use super::*;

#[test]
fn extractors_run_for_their_definitions_timeout_else_their_own_default() {
    let spring = json!({"id":"beans","extractor":"spring-di"});
    assert_eq!(timeout_ms(&spring), 180_000);
    let mut shorter = spring.clone();
    shorter["execution"] = json!({"timeoutMs": 45_000});
    assert_eq!(timeout_ms(&shorter), 45_000);
    // Each built-in declares its own: a toolchain gets minutes, an extractor that reads files keeps 30 s.
    assert_eq!(timeout_ms(&json!({"id":"api","extractor":"dotnet-public-api"})), 300_000);
    assert_eq!(timeout_ms(&json!({"id":"deps","extractor":"cargo-dependencies"})), 180_000);
    assert_eq!(timeout_ms(&json!({"id":"jobs","extractor":"github-actions-jobs"})), 30_000);
    assert_eq!(timeout_ms(&json!({"id":"custom","extractor":{"command":["node","x.js"]}})), 30_000);
    // A definition may give a cold toolchain longer than any default, up to an hour.
    let go = json!({"id":"go","extractor":"go-public-api","execution":{"timeoutMs": MAX_TIMEOUT_MS}});
    assert_eq!(timeout_ms(&go), 3_600_000);
    // Sized for a cold cache on a 2-vCPU runner, a first run's.
    assert_eq!(timeout_ms(&json!({"id":"go","extractor":"go-public-api"})), 600_000);
    assert_eq!(timeout_ms(&json!({"id":"deps","extractor":"nuget-dependencies"})), 420_000);
    assert_eq!(timeout_text(30_000), "30 s");
    assert_eq!(timeout_text(180_000), "3 min");
    assert_eq!(timeout_text(150_000), "2 min 30 s");
}

#[test]
fn a_scripted_built_in_reads_what_the_built_in_reads_unless_its_definition_declares_more() {
    let inputs = json!({"workflowPath": ".github/workflows/ci.yml"});
    let named = json!({"id": "jobs", "extractor": "github-actions-jobs", "inputs": inputs});
    assert_eq!(
        effective_scope(&named),
        Some(vec![Entry::File(".github/workflows/ci.yml".to_owned())])
    );
    // A script that changes nothing reads what the built-in does, so it can't rename what it draws.
    let mut scripted = json!({"id": "jobs", "extractor": {"builtin": "github-actions-jobs", "script": "jobs.star"}, "inputs": inputs});
    assert_eq!(effective_scope(&scripted), effective_scope(&named));
    // One whose script reads more declares it.
    scripted["execution"] = json!({"scope": [".github/workflows"]});
    assert_eq!(
        effective_scope(&scripted),
        Some(vec![Entry::Declared(".github/workflows".to_owned())])
    );
}

#[test]
fn a_built_in_input_path_it_cant_be_scoped_to_fails_rather_than_widening_its_scope() {
    let scoped = |inputs: Value| json!({"id": "api", "extractor": "openapi-spec", "inputs": inputs});
    // A declared path's `..` is resolved by its text.
    assert_eq!(
        effective_scope(&scoped(json!({"document": "api/../openapi.yaml"}))),
        Some(vec![Entry::File("openapi.yaml".to_owned())])
    );
    let backslash = "inputs.document: Use / to separate the folders of a declared path, not \\: api\\openapi.yaml";
    for (definition, pointer, message) in [
        (scoped(json!({"document": "api\\openapi.yaml"})), "/inputs/document", backslash),
        (
            scoped(json!({"document": "../openapi.yaml"})),
            "/inputs/document",
            "inputs.document names ../openapi.yaml, which leaves the repository",
        ),
        (
            scoped(json!({"document": "/"})),
            "/inputs/document",
            "inputs.document names /, which leaves the repository",
        ),
        // So is a path that widens its scope rather than drawing it.
        (
            json!({"id": "deps", "extractor": "nuget-dependencies", "inputs": {"projects": ["../../outside.csproj"]}}),
            "/inputs/projects",
            "inputs.projects names ../../outside.csproj, which leaves the repository",
        ),
        // A glob the built-in leaves out of its scope is checked all the same.
        (
            json!({"id": "db", "extractor": "jpa-schema", "inputs": {"sources": ["src\\*.java"]}}),
            "/inputs/sources",
            "inputs.sources: Use / to separate the folders of a declared path, not \\: src\\*.java",
        ),
    ] {
        let error = crate::project::check(&definition).unwrap_err();
        assert_eq!(crate::artifact::error_pointer(&error).as_deref(), Some(pointer), "{definition}");
        assert!(format!("{error:#}").starts_with(message), "{definition}: {error:#}");
        // Were it run unchecked, it would read nothing, never the whole revision, whatever the revision holds.
        let scope = effective_scope(&definition).expect("a scope");
        let marker = format!("{}/data.txt", super::super::scope::NOTHING);
        let files = vec![marker.clone(), "openapi.yaml".to_owned()];
        let held = super::super::scope::expand(&scope, &files);
        assert!(
            files.iter().all(|file| !super::super::scope::holds(&held, file)),
            "{definition}: {held:?}"
        );
    }
}

#[test]
fn a_path_a_built_ins_input_names_is_never_matched_as_a_glob() {
    let files = vec!["obj/o/project.assets.json".to_owned(), "src/App.csproj".to_owned()];
    let named = |paths: Value| json!({"id": "deps", "extractor": "nuget-dependencies", "inputs": {"assetsPaths": paths}});
    // A path that reads as a glob, missing here, holds only itself: none of the revision's files.
    let scope = effective_scope(&named(json!(["obj/[old]/project.assets.json"]))).expect("a scope");
    assert_eq!(scope, [Entry::File("obj/[old]/project.assets.json".to_owned())]);
    let held = super::super::scope::expand(&scope, &files);
    assert_eq!(held, ["obj/[old]/project.assets.json"]);
    assert!(files.iter().all(|file| !super::super::scope::holds(&held, file)), "{held:?}");
    assert!(files.iter().all(|file| !super::super::scope::within(&scope, file)), "{scope:?}");
    // The same glob declared in execution.scope is one.
    let mut declared = named(json!(["obj/[old]/project.assets.json"]));
    declared["execution"] = json!({"scope": ["obj/[o]/project.assets.json"]});
    let scope = effective_scope(&declared).expect("a scope");
    assert_eq!(super::super::scope::expand(&scope, &files), ["obj/o/project.assets.json"]);
    assert!(super::super::scope::within(&scope, "obj/o/project.assets.json"));
}

#[test]
fn a_file_a_built_ins_input_names_grants_nothing_under_a_directory_of_its_name() {
    let named = json!({"id": "deps", "extractor": "nuget-dependencies", "inputs": {"assetsPaths": ["obj/project.assets.json"]}});
    let scope = effective_scope(&named).expect("a scope");
    assert_eq!(scope, [Entry::File("obj/project.assets.json".to_owned())]);
    let files = vec!["obj/project.assets.json/data.json".to_owned()];
    let held = super::super::scope::expand(&scope, &files);
    assert!(files.iter().all(|file| !super::super::scope::holds(&held, file)), "{held:?}");
    // Nor is a build output under it in the scope.
    assert!(!super::super::scope::within(&scope, "obj/project.assets.json/data.json"));
    // A folder input holds what is in it.
    let out = json!({"id": "db", "extractor": "drizzle-schema", "inputs": {"out": "drizzle"}});
    let scope = effective_scope(&out).expect("a scope");
    assert_eq!(scope, [Entry::Path("drizzle".to_owned())]);
    assert!(super::super::scope::within(&scope, "drizzle/0001_init.sql"));
}

#[test]
fn a_file_input_that_names_the_repositorys_root_reads_nothing() {
    let files = vec!["openapi.yaml".to_owned(), "src/a.ts".to_owned()];
    for definition in [
        json!({"id": "api", "extractor": "openapi-spec", "inputs": {"document": "."}}),
        json!({"id": "api", "extractor": "openapi-spec", "inputs": {"document": "./"}}),
        json!({"id": "api", "extractor": "openapi-spec", "inputs": {"document": "././"}}),
        json!({"id": "deps", "extractor": "nuget-dependencies", "inputs": {"assetsPaths": ["./", "obj/project.assets.json"]}}),
    ] {
        let scope = effective_scope(&definition).expect("a scope");
        // It adds nothing to the scope, whose provenance names only nonempty paths.
        assert!(scope.iter().all(|entry| !entry.as_str().is_empty()), "{definition}: {scope:?}");
        let held = super::super::scope::expand(&scope, &files);
        assert!(
            files.iter().all(|file| !super::super::scope::holds(&held, file)),
            "{definition}: {held:?}"
        );
        assert!(files.iter().all(|file| !super::super::scope::within(&scope, file)), "{definition}");
    }
    let document = json!({"id": "api", "extractor": "openapi-spec", "inputs": {"document": "./"}});
    assert_eq!(effective_scope(&document), Some(Vec::new()));
    // A folder input that names it is the whole revision, as before.
    assert_eq!(
        effective_scope(&json!({"id": "db", "extractor": "drizzle-schema", "inputs": {"out": "./"}})),
        None
    );
}
