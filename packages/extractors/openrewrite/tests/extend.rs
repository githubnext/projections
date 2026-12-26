//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's convention composed on top of the
//! built-in's default composition, through the public library alone, without changing the built-in. Its stage is the
//! example the README's "Extending" section shows.

use projections_extractor_openrewrite::{
    Options, Pipeline, STAGE_USES, Stage, comments, defaults, drawing, extract, parse, project_source, source_id,
};
use projections_extractor_sdk::{key, relationship, repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

/// The data table the team's own recipe exports: each source file's feature-flag checks.
const FLAG_CHECKS: &str = "com.example.table.FeatureFlagChecks";

/// The team's convention: its `FindFeatureFlags` recipe exports which feature flags each source file checks, a table
/// the built-in ignores. Each flag a drawn source checks is drawn, and the source checks it.
fn flags(root: Option<String>) -> Stage {
    Stage::new("feature-flags", move |database| {
        // Its source files are placed as the built-in's are, from the root the definition gives.
        let drawing = drawing(database.cx, root.as_deref())?;
        for path in &database.beside {
            let text = database.cx.read_source(path)?;
            if !comments(&text).0.iter().any(|comment| comment == &format!("@name {FLAG_CHECKS}")) {
                continue;
            }
            let table = parse(&text)?;
            let column = |name: &str| table.header.iter().position(|header| header == name);
            let (Some(file), Some(flag)) = (column("sourceFile"), column("flag")) else {
                anyhow::bail!("{path} has no sourceFile and flag columns");
            };
            for row in &table.rows {
                let Some(source) = project_source(&drawing, &row[file]) else {
                    continue;
                };
                let source = source_id(&source);
                if !database.graph.entities.contains_key(&source) {
                    continue;
                }
                let id = key(&["flag", &row[flag]]);
                database
                    .graph
                    .entities
                    .entry(id.clone())
                    .or_insert_with(|| json!({"id": id, "kind": "feature-flag", "label": row[flag]}));
                database.graph.relate(relationship("checks", &source, &id));
            }
        }
        Ok(())
    })
}

/// The convention on top of the built-in.
fn compose(options: &Options) -> Pipeline {
    defaults(options).after(STAGE_USES, [flags(options.root.clone())])
}

const CACHE: &str = "larkspur-core/src/test/java/com/example/larkspur/forecast/ForecastCacheTest.java";

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        match entry.file_type().unwrap().is_dir() {
            true => copy(&entry.path(), &to.join(entry.file_name())),
            false => {
                fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
            }
        }
    }
}

/// The extraction `pipeline` make of the fixture's head with `inputs`, with the team's table beside OpenRewrite's.
fn extraction(compose: impl FnOnce(&Options) -> Pipeline, inputs: &Value) -> Value {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../openrewrite-data-tables/tests/fixtures/junit5-migration/after");
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().canonicalize().unwrap();
    copy(&fixture, &root);
    fs::write(
        root.join(format!("rewrite/{FLAG_CHECKS}.csv")),
        format!("# @name {FLAG_CHECKS}\nsourceFile,flag\n{CACHE},forecast-cache-v2\n{CACHE},forecast-cache-v2\nunknown/src/main/java/A.java,retired\n"),
    )
    .unwrap();
    let definition = json!({"id": "openrewrite", "extractor": "openrewrite-data-tables", "inputs": inputs});
    let cx = testing::context(&root, definition).with_files(repository_files(&root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose)).unwrap()
}

#[test]
fn a_teams_own_data_table_composes_on_the_default() {
    // Declared tables, and the tables found without inputs.tables, as CI exports them.
    for (inputs, ignored) in [
        (json!({"tables": "rewrite"}), json!([format!("rewrite/{FLAG_CHECKS}.csv")])),
        (json!({}), json!([])),
    ] {
        let built_in = extraction(defaults, &inputs);
        let extended = extraction(compose, &inputs);

        // The built-in doesn't read the team's table.
        assert_eq!(built_in["metadata"]["ignoredFiles"], ignored, "{inputs}");
        let flags = |extraction: &Value| {
            extraction["entities"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|entity| entity["kind"] == "feature-flag")
                .map(|entity| entity["label"].clone())
                .collect::<Vec<_>>()
        };
        assert!(flags(&built_in).is_empty());

        // Only the flag a drawn source checks is drawn, once.
        assert_eq!(flags(&extended), [json!("forecast-cache-v2")], "{inputs}");
        let checks: Vec<(Value, Value)> = extended["relationships"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|edge| edge["kind"] == "checks")
            .map(|edge| (edge["from"].clone(), edge["to"].clone()))
            .collect();
        assert_eq!(checks, [(json!(source_id(CACHE)), json!("flag:forecast-cache-v2"))]);

        // Everything else is as the built-in draws it: the same entities, relationships and metadata.
        let mut restored = extended.clone();
        restored["entities"]
            .as_array_mut()
            .unwrap()
            .retain(|entity| entity["kind"] != "feature-flag");
        restored["relationships"]
            .as_array_mut()
            .unwrap()
            .retain(|edge| edge["kind"] != "checks");
        assert_eq!(restored, built_in);
    }
}

#[test]
fn a_nested_project_reads_the_teams_table_beside_a_table_outside_it() {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().canonicalize().unwrap();
    fs::create_dir_all(root.join("app/src/main/java/a")).unwrap();
    fs::write(root.join("app/src/main/java/a/App.java"), "").unwrap();
    fs::create_dir_all(root.join("tables")).unwrap();
    fs::write(
        root.join("tables/TypeUses.csv"),
        "sourceFile,concreteType\napp/src/main/java/a/App.java,java.time.Instant\n",
    )
    .unwrap();
    fs::write(
        root.join(format!("tables/{FLAG_CHECKS}.csv")),
        format!("# @name {FLAG_CHECKS}\nsourceFile,flag\napp/src/main/java/a/App.java,clock-skew\n"),
    )
    .unwrap();
    let definition = json!({"id": "openrewrite", "extractor": "openrewrite-data-tables", "inputs": {"tables": "../tables/TypeUses.csv"}});
    let mut request = testing::request(&root, definition, false);
    request["repository"]["project"] = json!("app");
    let cx = projections_extractor_sdk::Context::new("openrewrite-data-tables", request)
        .unwrap()
        .with_files(repository_files(&root).unwrap());
    let extraction = testing::extract(&cx, |cx| extract(cx, compose)).unwrap();
    let edge = extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .find(|edge| edge["kind"] == "checks")
        .unwrap();
    assert_eq!(
        (&edge["from"], &edge["to"]),
        (&json!(source_id("src/main/java/a/App.java")), &json!("flag:clock-skew"))
    );
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let scratch = tempfile::tempdir().unwrap();
    let definition = json!({"id": "openrewrite", "extractor": "openrewrite-data-tables", "inputs": {"tables": "rewrite"}});
    let cx = testing::context(scratch.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| defaults(options).after("graph", [flags(None)]))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a stage after `graph`")
            && error.contains("openrewrite-data-tables/tables, openrewrite-data-tables/uses, openrewrite-data-tables/dependencies"),
        "{error}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let scratch = tempfile::tempdir().unwrap();
    let definition = json!({"id": "openrewrite", "extractor": "openrewrite-data-tables", "inputs": {"tables": "rewrite"}});
    let cx = testing::context(scratch.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| {
        defaults(options)
            .before(
                "openrewrite-data-tables/tables",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .after("graph", [flags(None)])
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("a stage after `graph`, which it doesn't have"), "{error}");
}

#[test]
fn the_first_missing_stage_is_reported_and_cannot_be_left_out() {
    let composition = || {
        defaults(&Options::default())
            .replace("nope", Stage::new("mine", |_| Ok(())))
            .without("missing nope")
            .before("also-nope", vec![])
    };
    let checked = format!("{:#}", composition().check().unwrap_err());
    let scratch = tempfile::tempdir().unwrap();
    let definition = json!({"id": "openrewrite", "extractor": "openrewrite-data-tables", "inputs": {"tables": "rewrite"}});
    let cx = testing::context(scratch.path(), definition).with_files(vec![]);
    let error = extract(&cx, |_| composition()).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}

#[test]
fn the_inputs_are_read_before_the_composition_is_checked() {
    let scratch = tempfile::tempdir().unwrap();
    let definition =
        json!({"id": "openrewrite", "extractor": "openrewrite-data-tables", "inputs": {"tables": "rewrite", "detail": "nope"}});
    let cx = || testing::context(scratch.path(), definition.clone()).with_files(vec![]);
    // `inputs.detail` isn't one it knows: that fails first, as the options a composition is made from.
    let read = format!("{:#}", extract(&cx(), defaults).unwrap_err());
    assert!(read.contains("inputs.detail"), "{read}");
    let error = format!(
        "{:#}",
        extract(&cx(), |options| defaults(options).after("graph", [flags(None)])).unwrap_err()
    );
    assert!(error.contains("inputs.detail"), "{error}");
}
