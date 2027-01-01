//! Prisma schema: the tables, columns, keys, indexes, relations and enums a Prisma project's schema declares.
//!
//! The built-in is `@githubnext/projections-prisma`'s composition (`packages/extractors/prisma-schema/src/prisma.ts`,
//! `extractProject`), which the Node helper Projections ships runs (`../typescript-support`) with the machine's Node.js
//! (`.decisions/0116-prisma-read-by-the-prisma-package.md`, `.decisions/0102-built-ins-bundled-until-their-package-publishes.md`).
//! It reads a Prisma 5–7 schema with the project's own installed Prisma (its schema engine), and a Prisma 8 schema
//! (`// use prisma-8`) from the `contract.json` the project commits. This crate describes it, and holds what must run
//! before or without Node: its inputs' checks (`inputs.conventions` included), a pre-exported snapshot, the extraction
//! of a revision without a schema, and whether a schema is Prisma 8, which `projections explore` reads too.

use anyhow::Result;
use projections_extractor_conventions::constants::FIELDS;
use projections_extractor_conventions::fields::{self, Kind, Spec};
use projections_extractor_conventions::{Problems, Unread, pointer, root};
use projections_extractor_sdk::{Context, Descriptor, Diagnostic, Program, extraction, fail, pre_exported_snapshot, strings, text};
use serde_json::{Value, json};

pub const ID: &str = "prisma-schema";
/// Whether it may run ecosystem tools or repository code with some inputs, which the catalog publishes as its `trust`.
pub const MAY_RUN_TOOLS: bool = false;

/// The extraction's schema.
const SCHEMA: &str = "database/v0";

/// The schema files discovered without `inputs.schema` or `inputs.schemas`.
const DISCOVERED: &str = "**/*.prisma";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Prisma schema",
        description: "Prisma data model: tables, columns, keys, indexes, relations and enums",
        schema: SCHEMA,
        renderer: "database",
        access: projections_extractor_sdk::Access::Checkout,
        // A Prisma 5–7 schema is read through the project's installed Prisma.
        determinism: projections_extractor_sdk::Determinism::Environmental,
        inputs: json!({"schema":"Prisma schema file or folder; otherwise discovers .prisma files","schemas":"Multiple schema files or folders","snapshot":"Pre-exported effective schema","conventions":"Data fields from documentation tags (fields)"}),
        template_inputs: None,
        template_execution: None,
        detects: &["*.prisma", "**/*.prisma"],
        ..Descriptor::default()
    }
}

/// It reads the project's files and loads the project's own Prisma schema engine, which reaches nothing: no input
/// needs trust.
pub fn runs_tools(_inputs: &Value) -> bool {
    false
}

/// Checks `inputs` when the definition loads: its conventions (`inputs.conventions`, `docs/contracts/conventions.md`,
/// deprecated by `.decisions/0120-every-built-in-can-be-customized.md`): data fields from documentation tags, drawn on tables,
/// views, columns and enums by `@githubnext/projections-prisma`'s ready-made `tags()` stage (`src/prisma.ts`).
pub fn check_inputs(inputs: &Value) -> Result<(), Problems> {
    conventions(inputs)
}

/// The sections the built-in reads.
pub const SECTIONS: [&str; 1] = [FIELDS];

/// The shared sections it declines, and why.
pub const UNREAD: [Unread<'static>; 1] = [Unread {
    section: projections_extractor_conventions::constants::NAMING,
    reason: "Prisma names tables and columns only with `@@map` and `@map` and applies no naming strategy, so an unmapped name is the database's own",
}];

/// The data the built-in draws on each kind, which a convention can't replace (`tags()`' `DRAWN`).
const TABLE_DATA: [&str; 2] = ["namespace", "provider"];
const COLUMN_DATA: [&str; 9] = [
    "table",
    "type",
    "nativeType",
    "databaseType",
    "nullable",
    "list",
    "hasDefault",
    "default",
    "updatedAt",
];
const ENUM_DATA: [&str; 2] = ["values", "namespace"];

/// The kinds of item a field convention is drawn on, and the data the built-in already draws on each.
pub fn spec() -> Spec {
    Spec {
        kinds: vec![
            Kind {
                name: "table",
                drawn: &TABLE_DATA,
            },
            Kind {
                name: "view",
                drawn: &TABLE_DATA,
            },
            Kind {
                name: "column",
                drawn: &COLUMN_DATA,
            },
            Kind {
                name: "enum",
                drawn: &ENUM_DATA,
            },
        ],
    }
}

/// The definition's conventions, checked: `Err` names every problem, each at its pointer.
fn conventions(inputs: &Value) -> Result<(), Problems> {
    let mut problems = Problems::default();
    if let Some(sections) = projections_extractor_conventions::sections(inputs, crate::ID, &SECTIONS, &UNREAD, &mut problems)
        && let Some(section) = sections.get(FIELDS)
    {
        fields::read(section, &pointer(&root(), FIELDS), &spec(), &mut problems);
    }
    problems.or(())
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    if inputs.get("snapshot").is_some() {
        return named(inputs, &["snapshot"]);
    }
    let schemas = named(inputs, &["schema", "schemas"]);
    if schemas.is_empty() {
        return under(".", &["**/*.prisma", "**/*.json"]);
    }
    let mut hints = schemas.clone();
    hints.extend(
        schemas
            .iter()
            .filter_map(|path| path.strip_suffix(".prisma").map(|stem| format!("{stem}.json"))),
    );
    hints.push("**/contract.json".to_owned());
    hints
}

/// The programs this extractor runs with `inputs`, which `projections doctor` and `explore` check are installed: the
/// Node.js the built-in runs on. A pre-exported snapshot is read without it.
pub fn programs(inputs: &Value) -> Vec<Program> {
    if !reads_with_node(inputs) {
        return vec![];
    }
    vec![Program::fixed("node", projections_extractor_typescript_support::INSTALL_NODE)]
}

/// Whether it reads the revision with Node, with `inputs`: anything but a snapshot, which it reads in Rust.
pub fn reads_with_node(inputs: &Value) -> bool {
    inputs.get("snapshot").is_none()
}

/// Whether a run with `inputs` on a revision may load the project's installed Prisma, given the revision's `files`
/// under the project and `read`, which reads several of them at once (`None` for one it can't): unless it reads a
/// snapshot, it does when any schema file `inputs` selects isn't Prisma 8. Prisma 8 schemas are read from the
/// `contract.json` the project commits, with no installed package, as is a revision without a schema. A selection this
/// can't follow as the package does (a path above the project, say) may load it.
pub fn loads_installed_prisma(inputs: &Value, files: &[String], read: &dyn Fn(&[String]) -> Vec<Option<String>>) -> bool {
    if !reads_with_node(inputs) {
        return false;
    }
    let Some(selected) = selected_schemas(inputs, files) else {
        return true;
    };
    if selected.is_empty() {
        return false;
    }
    let selected: Vec<String> = selected.into_iter().cloned().collect();
    let sources = read(&selected);
    sources.len() != selected.len() || !sources.iter().all(|source| source.as_deref().is_some_and(is_prisma_8))
}

/// The schema files among `files` that `inputs` may select, as the package's `schemaFiles` selects them or more: each
/// named file, and each `.prisma` file under a named folder, or every `.prisma` file with neither input. `None` for a
/// selection it can't follow: not a list of paths, or a path that is absolute or goes up a folder.
fn selected_schemas<'a>(inputs: &Value, files: &'a [String]) -> Option<std::collections::BTreeSet<&'a String>> {
    let named = match inputs.get("schemas").or_else(|| inputs.get("schema")) {
        None => return Some(files.iter().filter(|file| file.ends_with(".prisma")).collect()),
        Some(Value::String(schema)) => vec![schema.as_str()],
        Some(Value::Array(schemas)) => schemas.iter().map(Value::as_str).collect::<Option<_>>()?,
        Some(_) => return None,
    };
    let mut selected = std::collections::BTreeSet::new();
    for entry in named {
        if entry.starts_with('/') || entry.contains(['\\', ':']) {
            return None;
        }
        let mut parts = Vec::new();
        for part in entry.split('/') {
            match part {
                "" | "." => {}
                ".." => return None,
                part => parts.push(part),
            }
        }
        let relative = parts.join("/");
        let prefix = if relative.is_empty() {
            String::new()
        } else {
            format!("{relative}/")
        };
        selected.extend(
            files
                .iter()
                .filter(|file| **file == relative || (file.starts_with(&prefix) && file.ends_with(".prisma"))),
        );
    }
    Some(selected)
}

/// Whether Prisma treats a schema source as Prisma 8: its first line is `// use prisma-8`, or the legacy
/// `// use prisma-next`, as `@githubnext/projections-prisma`'s `isPrisma8` reads it. `projections explore` reads it
/// before any program runs; `tests/prisma-8-markers.txt` holds both to the same cases.
pub fn is_prisma_8(source: &str) -> bool {
    // JavaScript's \s includes the BOM, but not the next-line character.
    let js_whitespace = |c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}';
    let source = source.trim_start_matches(js_whitespace);
    let Some(source) = source.strip_prefix("//") else {
        return false;
    };
    let source = source.trim_start_matches(' ');
    let Some(source) = source.strip_prefix("use ") else {
        return false;
    };
    let source = source.trim_start_matches(' ');
    let Some(suffix) = source.strip_prefix("prisma-8").or_else(|| source.strip_prefix("prisma-next")) else {
        return false;
    };
    suffix.chars().next().is_none_or(js_whitespace)
}

/// What the definition reads, checked as the package checks it: a pre-exported snapshot, or the schema files it
/// selects (`None` discovers every `.prisma` file).
enum Reading {
    Snapshot(String),
    Schemas(Option<Vec<String>>),
}

/// The failure of an `inputs.schema` or `inputs.schemas` that doesn't name schema files, for `error`.
fn invalid_schemas(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.schemas isn't a list of schema paths: name each schema file or folder, relative to the project",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The definition's inputs, failing as the built-in does on an invalid one: the snapshot, else the schemas, then the
/// conventions. `inputs.schemas` wins over `inputs.schema`.
fn reading(inputs: &Value) -> Result<Reading> {
    if let Some(snapshot) = inputs.get("snapshot") {
        let snapshot = text(snapshot, "inputs.snapshot").map_err(|error| {
            fail(
                "inputs.snapshot isn't a file: set it to the pre-exported schema's path",
                Some(Diagnostic::new(format!("{error:#}"))),
            )
        })?;
        return Ok(Reading::Snapshot(snapshot.to_owned()));
    }
    let schemas = match inputs.get("schemas").or_else(|| inputs.get("schema")) {
        Some(Value::String(schema)) => Some(vec![schema.clone()]),
        Some(value) => Some(strings(value, "Prisma schemas").map_err(|error| invalid_schemas(&error))?),
        None => None,
    };
    for schema in schemas.iter().flatten() {
        text(&json!(schema), "Prisma schemas").map_err(|error| invalid_schemas(&error))?;
    }
    if schemas.as_ref().is_some_and(Vec::is_empty) {
        return Err(fail(
            "inputs.schemas names no schema: name a schema file or folder, or leave it out to read every .prisma file",
            Some(Diagnostic::new("inputs.schemas is an empty list")),
        ));
    }
    check_inputs(inputs).map_err(|problems| anyhow::Error::from(problems.invalid()))?;
    Ok(Reading::Schemas(schemas))
}

/// The extraction of a revision without the schema files the definition selects (one from before Prisma was adopted,
/// or before the schema it names was added): absent, as the package's is, with nothing it needs Node to read. Each
/// selection the revision lacks is a missing input, also when another is there. `None` for any other revision.
fn without_schema(cx: &Context, schemas: Option<&[String]>) -> Result<Option<Value>> {
    let Some(schemas) = schemas else {
        let files = cx.files()?;
        return Ok((!cx.subject_matches(DISCOVERED, files)?).then(|| extraction(SCHEMA, vec![], vec![], None)));
    };
    let mut found = false;
    for selection in schemas {
        let trimmed = selection.trim_end_matches('/');
        let unreadable = |error: anyhow::Error| {
            fail(
                "A schema inputs.schemas names can't be read: name a schema file or folder within the project",
                Some(Diagnostic::new(format!("{error:#}")).at(trimmed, None)),
            )
        };
        if cx.subject_exists(trimmed).map_err(unreadable)? {
            found = true;
        } else {
            cx.missing_input(trimmed);
        }
    }
    Ok((!found).then(|| extraction(SCHEMA, vec![], vec![], None)))
}

/// The revision's Prisma schema, read by `@githubnext/projections-prisma` in the Node helper; a pre-exported snapshot,
/// or a revision without a schema, without it. Interim, as the bridge that runs the package is: once the package
/// publishes to npm, a definition runs it as a custom extractor, and this name is deprecated, then removed
/// (`.decisions/0102-built-ins-bundled-until-their-package-publishes.md`).
pub fn collect(cx: &Context) -> Result<Value> {
    match reading(&cx.definition()["inputs"])? {
        Reading::Snapshot(snapshot) => pre_exported_snapshot(cx, &snapshot).map_err(|error| {
            // A failure the SDK already reports, such as an unreadable path, keeps its own summary.
            if error.chain().any(|cause| cause.is::<projections_extractor_sdk::Failed>()) {
                return error;
            }
            fail(
                "The snapshot inputs.snapshot names isn't a database extraction: export it again",
                Some(Diagnostic::new(format!("{error:#}")).at(&snapshot, None)),
            )
        }),
        Reading::Schemas(schemas) => match without_schema(cx, schemas.as_deref())? {
            Some(absent) => Ok(absent),
            None => {
                let mut extraction = projections_extractor_typescript_support::node_helper(cx)?;
                // A number past JavaScript's safe integers comes as the exact number it is.
                projections_extractor_sdk::numbers::read_written(&mut extraction);
                Ok(extraction)
            }
        },
    }
}

#[cfg(test)]
mod tests;
