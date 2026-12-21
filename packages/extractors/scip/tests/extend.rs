//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's conventions composed on top of the
//! built-in's default composition, through the public library alone, without changing the built-in. Its stages are the
//! examples the README's "Extending" section shows.

use projections_extractor_scip::{
    Document, Index, Occurrence, Options, Pipeline, STAGE_DOCUMENTS, STAGE_GRAPH, Stage, SymbolRole, defaults, extract, file_id,
};
use projections_extractor_sdk::{key, relationship, testing};
use protobuf::Message;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;

/// The team's codegen writes `__generated__/` files, which nobody reviews: their references aren't the code's.
fn generated() -> Stage {
    Stage::new("generated", |database| {
        database.documents.retain(|file, _| !file.contains("/__generated__/"));
        Ok(())
    })
}

/// The team's layout: each directory under `src/` is a component, drawn around its files.
fn components() -> Stage {
    Stage::new("components", |database| {
        let mut components = BTreeSet::new();
        for file in database.connections.keys().flat_map(|(from, to)| [from, to]) {
            let Some(component) = file
                .strip_prefix("src/")
                .and_then(|rest| rest.split_once('/'))
                .map(|(name, _)| name)
            else {
                continue;
            };
            if components.insert(component.to_owned()) {
                let id = key(&["component", component]);
                database.entities.push(json!({"id": id, "kind": "component", "label": component}));
            }
            let edge = relationship("contains", &key(&["component", component]), &file_id(file));
            if !database.relationships.contains(&edge) {
                database.relationships.push(edge);
            }
        }
        Ok(())
    })
}

/// The conventions on top of the built-in.
fn compose(options: &Options) -> Pipeline {
    defaults(options)
        .after(STAGE_DOCUMENTS, [generated()])
        .after(STAGE_GRAPH, [components()])
}

fn occurrence(line: i32, symbol: &str, roles: i32) -> Occurrence {
    Occurrence {
        range: vec![line, 0, 6],
        symbol: symbol.into(),
        symbol_roles: roles,
        ..Default::default()
    }
}

const INVOICE: &str = "scip-typescript npm shop 1.0.0 src/billing/`invoice.ts`/Invoice#";
const USER: &str = "scip-typescript npm shop 1.0.0 src/users/`user.ts`/User#";
const SCHEMA: &str = "scip-typescript npm shop 1.0.0 src/billing/__generated__/`schema.ts`/InvoiceRow#";
const FILES: [&str; 4] = [
    "src/billing/invoice.ts",
    "src/billing/__generated__/schema.ts",
    "src/users/user.ts",
    "index.scip",
];

/// The extraction `pipeline` make of an index where invoices refer to users and the generated schema, and the schema
/// refers to invoices.
fn extraction(compose: impl FnOnce(&Options) -> Pipeline) -> Value {
    let definition = SymbolRole::Definition as i32;
    let document = |path: &str, occurrences: Vec<Occurrence>| Document {
        relative_path: path.into(),
        occurrences,
        ..Default::default()
    };
    let index = Index {
        documents: vec![
            document(
                "src/billing/invoice.ts",
                vec![occurrence(0, INVOICE, definition), occurrence(1, USER, 0), occurrence(2, SCHEMA, 0)],
            ),
            document(
                "src/billing/__generated__/schema.ts",
                vec![occurrence(0, SCHEMA, definition), occurrence(1, INVOICE, 0)],
            ),
            document("src/users/user.ts", vec![occurrence(0, USER, definition)]),
        ],
        ..Default::default()
    };
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().canonicalize().unwrap();
    fs::write(root.join("index.scip"), index.write_to_bytes().unwrap()).unwrap();
    let definition = json!({"id": "impact", "extractor": "scip-file-references", "inputs": {"index": "index.scip"}});
    let cx = testing::context(&root, definition).with_files(FILES.iter().map(|file| (*file).to_owned()).collect());
    testing::extract(&cx, |cx| extract(cx, compose)).unwrap()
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

#[test]
fn a_teams_generated_files_and_components_compose_on_the_default() {
    let built_in = extraction(defaults);
    let extended = extraction(compose);

    let schema = file_id("src/billing/__generated__/schema.ts");
    assert!(ids(&built_in["entities"], "file").contains(&schema));
    assert!(ids(&built_in["entities"], "component").is_empty());

    // The generated schema is gone, with its references in both directions.
    assert_eq!(
        ids(&extended["entities"], "file"),
        [file_id("src/billing/invoice.ts"), file_id("src/users/user.ts")]
    );
    assert_eq!(
        ids(&extended["relationships"], "references"),
        ["references:src%2Fbilling%2Finvoice.ts:src%2Fusers%2Fuser.ts"]
    );
    assert_eq!(ids(&extended["entities"], "component"), ["component:billing", "component:users"]);
    assert_eq!(
        ids(&extended["relationships"], "contains"),
        [
            "contains:component%3Abilling:file%3Asrc%252Fbilling%252Finvoice.ts",
            "contains:component%3Ausers:file%3Asrc%252Fusers%252Fuser.ts"
        ]
    );

    // Everything else is as the built-in draws it: what the schema isn't part of, and the rest of the metadata.
    let kept = |extraction: &Value, collection: &str| -> Vec<Value> {
        extraction[collection]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["kind"] != "component" && item["kind"] != "contains")
            .filter(|item| item["id"] != schema && item["from"] != schema && item["to"] != schema)
            .cloned()
            .collect()
    };
    for collection in ["entities", "relationships"] {
        assert_eq!(kept(&extended, collection), kept(&built_in, collection), "{collection}");
    }
    // The invoice's reference to the schema now names a symbol no reviewed file defines.
    assert_eq!(built_in["metadata"]["externalReferences"], 0);
    let mut metadata = extended["metadata"].clone();
    assert_eq!(metadata["externalReferences"], 1);
    metadata["externalReferences"] = json!(0);
    assert_eq!(metadata, built_in["metadata"]);
}

#[test]
fn a_composition_naming_a_stage_it_lacks_fails() {
    let scratch = tempfile::tempdir().unwrap();
    let definition = json!({"id": "impact", "extractor": "scip-file-references", "inputs": {"index": "index.scip"}});
    let cx = testing::context(scratch.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| defaults(options).before("files", [generated()]))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("a stage before `files`") && error.contains("scip-file-references/index, scip-file-references/documents, scip-file-references/definitions, scip-file-references/references, scip-file-references/graph"),
        "{error}"
    );
}

#[test]
fn a_missing_stage_fails_the_composition_before_an_earlier_stage_that_fails() {
    let scratch = tempfile::tempdir().unwrap();
    let definition = json!({"id": "impact", "extractor": "scip-file-references", "inputs": {"index": "index.scip"}});
    let cx = testing::context(scratch.path(), definition).with_files(vec![]);
    let error = extract(&cx, |options| {
        defaults(options)
            .before(
                "scip-file-references/index",
                [Stage::new("fails", |_| anyhow::bail!("an earlier stage failed"))],
            )
            .before("files", [generated()])
    })
    .unwrap_err()
    .to_string();
    assert!(error.contains("a stage before `files`, which it doesn't have"), "{error}");
}

#[test]
fn the_first_missing_stage_is_reported_and_cannot_be_left_out() {
    let composition = |options: &Options| {
        defaults(options)
            .replace("nope", Stage::new("mine", |_| Ok(())))
            .without("missing nope")
            .before("also-nope", vec![])
    };
    let checked = format!("{:#}", composition(&Options::default()).check().unwrap_err());
    let scratch = tempfile::tempdir().unwrap();
    let definition = json!({"id": "impact", "extractor": "scip-file-references", "inputs": {"index": "index.scip"}});
    let cx = testing::context(scratch.path(), definition).with_files(vec![]);
    let error = extract(&cx, composition).unwrap_err().to_string();
    for error in [checked, error] {
        assert!(error.contains("a stage in place of `nope`, which it doesn't have"), "{error}");
        assert!(!error.contains("missing nope"), "{error}");
    }
}

#[test]
fn the_inputs_are_read_before_the_composition_is_checked() {
    let scratch = tempfile::tempdir().unwrap();
    let definition = json!({"id": "impact", "extractor": "scip-file-references", "inputs": {"index": "index.scip", "root": 5}});
    let cx = || testing::context(scratch.path(), definition.clone()).with_files(vec![]);
    // The composition is made from the inputs, so `inputs.root`, which isn't a path, fails first.
    let read = format!("{:#}", extract(&cx(), defaults).unwrap_err());
    assert!(read.contains("inputs.root"), "{read}");
    let error = format!(
        "{:#}",
        extract(&cx(), |options| defaults(options).before("files", [generated()])).unwrap_err()
    );
    assert_eq!(error, read);
}
