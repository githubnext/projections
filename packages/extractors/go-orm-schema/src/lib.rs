//! Go ORM schema: the tables, columns, keys and indexes the models a Go application registers with xorm or GORM
//! declare in their struct tags, read from its source with no build and no database.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md): everything it extracts is the Go SDK's
//! public `goorm` package, and the program it runs, `cmd/go-orm-schema` in the Go SDK module, is that package's default
//! composition, `goorm.Main(goorm.Default)`. This crate only describes it, checks its conventions when the definition
//! loads, and starts that program with the project's own Go toolchain, passing it the extractor request, as the runner
//! passes one to a custom extractor that composes its own stages on top. The program uses only the Go standard
//! library, so building it needs neither a module cache nor the network.

use anyhow::Result;
use projections_extractor_conventions::constants::{COLUMNS, NAMING, TABLES};
use projections_extractor_conventions::naming::{self, Targets};
use projections_extractor_conventions::{Environment, Problems, Unread, pointer, root};
use projections_extractor_go_support::run_program;
use projections_extractor_sdk::{Context, Descriptor, Diagnostic, Trust, database_extraction, extraction, fail, strings, text};
use serde_json::{Value, json};

pub use projections_extractor_go_support::registrations::registers_models;

pub const ID: &str = "go-orm-schema";

/// The failure of a path `inputs.paths` names that can't be checked, as the program reports it.
const UNREADABLE_PATH: &str = "A path inputs.paths names can't be read: name a directory or file within the project";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Go ORM schema",
        description: "Tables, columns, keys and indexes of the xorm and GORM models a Go application registers, read from their struct tags",
        schema: "database/v0",
        renderer: "database",
        trust: Trust::WhenExecutingTools,
        access: projections_extractor_sdk::Access::Checkout,
        determinism: projections_extractor_sdk::Determinism::Environmental,
        inputs: json!({
            "paths": "Directories or files of Go source to read models from; otherwise every .go file but tests, vendor and testdata",
            "exclude": "Directories or files of Go source not to read, such as migrations that sync snapshots of tables the models already declare",
            "inferForeignKeys": "Set false to draw only the foreign keys GORM associations declare, without those inferred from <table>_id column names; default true",
            "conventions": "How the ORM names the tables it derives, such as a prefix (naming.tables)",
            "goHelperPath": "Optional compatible helper executable",
            "goPath": "Go executable"
        }),
        template_inputs: None,
        // Go finds the user's caches through HOME, or on Windows these.
        template_execution: Some(
            json!({"environment": ["HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "GOPATH", "GOCACHE", "GOMODCACHE"]}),
        ),
        detects: &["**/*.go"],
    }
}

/// It runs the project's Go toolchain to build and run its program.
pub fn requires_trust(_inputs: &Value) -> bool {
    true
}

/// The conventions it reads: the shared database `naming` convention, for tables only.
const SECTIONS: [&str; 1] = [NAMING];

/// The naming rules it applies, and why not the rest.
const TARGETS: Targets<'static> = Targets {
    read: &[TABLES],
    unread: &[Unread {
        section: COLUMNS,
        reason: "`go-orm-schema` applies `naming` to tables only: its columns are named by their tags or the ORM's own naming",
    }],
};

/// Checks `inputs` when the definition loads: its conventions (`docs/contracts/conventions.md`), a table naming rule as
/// data or a CEL hook, which the program reads again and applies as the Go SDK's `goorm` does. `Err` names every
/// problem, each at its pointer into the definition.
pub fn check_inputs(inputs: &Value) -> Result<(), Problems> {
    let mut problems = Problems::default();
    if let Some(sections) = projections_extractor_conventions::sections(inputs, ID, &SECTIONS, &[], &mut problems)
        && let Some(section) = sections.get(NAMING)
    {
        naming::read(section, &pointer(&root(), NAMING), &TARGETS, &Environment::new(), &mut problems);
    }
    problems.or(())
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    named_or(inputs, &["paths"], under(".", &["**/*.go"]))
}

/// The programs this extractor runs with `inputs`, which `projections doctor` and `explore` check are installed.
pub fn programs(inputs: &Value) -> Vec<projections_extractor_sdk::Program> {
    // A prebuilt helper runs instead of `go run` of the shipped one.
    if let Some(helper) = inputs.get("goHelperPath").and_then(Value::as_str) {
        return vec![projections_extractor_sdk::Program {
            input: Some("goHelperPath"),
            ..projections_extractor_sdk::Program::fixed(
                helper,
                "build the Go helper inputs.goHelperPath names, or remove inputs.goHelperPath to run the shipped helper with go",
            )
        }];
    }
    vec![projections_extractor_sdk::Program::named(
        inputs,
        "goPath",
        "go",
        "install Go (https://go.dev/doc/install)",
    )]
}

/// The Go SDK module's program that is this built-in.
pub const PROGRAM: &str = "./cmd/go-orm-schema";

pub fn collect(cx: &Context) -> Result<Value> {
    let paths = checked_paths(&cx.definition()["inputs"])?;
    if absent_subject(cx, paths.as_deref())? {
        return absent();
    }
    let request = serde_json::to_string(cx.request())?;
    database_extraction(run_program(cx, PROGRAM, vec![], Some(&request))?)
}

/// `inputs.paths` (a single path as a list of one), `None` without it, once `inputs.paths`, `inputs.exclude` and
/// `inputs.inferForeignKeys` are checked as the program checks them (the Go SDK's `goorm.ReadOptions`), failing as it
/// does, so an invalid input fails the same way without Go.
fn checked_paths(inputs: &Value) -> Result<Option<Vec<String>>> {
    let paths = listed(inputs, "paths")?;
    if paths.as_ref().is_some_and(Vec::is_empty) {
        return Err(fail(
            "inputs.paths names nothing: name at least one directory or file, or leave it out to read every Go source",
            Some(Diagnostic::new("inputs.paths must name at least one directory or file")),
        ));
    }
    listed(inputs, "exclude")?;
    if inputs.get("inferForeignKeys").is_some_and(|infer| !infer.is_boolean()) {
        return Err(fail(
            "inputs.inferForeignKeys isn't true or false: set it to one of them, or leave it out to infer foreign keys",
            Some(Diagnostic::new("inputs.inferForeignKeys must be true or false")),
        ));
    }
    Ok(paths)
}

/// The input `name`, a list of paths or a single one as a list of one, each a nonempty string without NULs.
fn listed(inputs: &Value, name: &str) -> Result<Option<Vec<String>>> {
    let label = format!("inputs.{name}");
    let paths = match inputs.get(name) {
        None => return Ok(None),
        Some(Value::String(path)) => vec![path.clone()],
        Some(value) => strings(value, &label).map_err(|error| invalid_paths(name, &error))?,
    };
    for path in &paths {
        text(&json!(path), &label).map_err(|error| invalid_paths(name, &error))?;
    }
    Ok(Some(paths))
}

/// The failure of an input `name` (`paths` or `exclude`) that isn't a list of paths, for `error`.
fn invalid_paths(name: &str, error: &anyhow::Error) -> anyhow::Error {
    fail(
        format!("inputs.{name} isn't a list of paths: name each directory or file, relative to the project"),
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// Whether the revision lacks what the definition reads, which needs no Go to say: no Go source when it reads every
/// one, or none of the `paths` it names. The anchors are then recorded as the program records them.
fn absent_subject(cx: &Context, paths: Option<&[String]>) -> Result<bool> {
    let files = cx.files()?;
    let Some(paths) = paths else {
        if files.iter().any(|file| file.ends_with(".go")) {
            return Ok(false);
        }
        cx.subject_matches(DISCOVERED, &[])?;
        return Ok(true);
    };
    if paths.iter().any(|path| listed_in(files, path)) {
        return Ok(false);
    }
    let mut found = false;
    for path in paths {
        found |= cx
            .subject_exists(path)
            .map_err(|error| fail(UNREADABLE_PATH, Some(Diagnostic::new(format!("{error:#}")))))?;
    }
    Ok(!found)
}

/// Whether `path`, as a definition names it, is one of `files` or a directory holding some.
fn listed_in(files: &[String], path: &str) -> bool {
    let mut path = path;
    while let Some(rest) = path.strip_prefix("./") {
        path = rest;
    }
    let path = path.trim_end_matches('/');
    path.is_empty() || path == "." || files.iter().any(|file| file == path || file.starts_with(&format!("{path}/")))
}

/// The glob the program discovers sources by, the subject's anchor when the definition names no paths.
const DISCOVERED: &str = "**/*.go";

/// The extraction of a revision without Go source, as the program writes it: no items, no models, and its
/// limitations.
fn absent() -> Result<Value> {
    let metadata = json!({
        "framework": "",
        "authority": AUTHORITY,
        "sources": [],
        "unresolved": [],
        "limitations": LIMITATIONS,
    });
    database_extraction(extraction("database/v0", vec![], vec![], Some(metadata)))
}

/// What the program says it reads, its metadata.authority: `goorm`'s, which a test keeps equal.
const AUTHORITY: &str = "Go struct tags of the registered xorm and GORM models, read statically by Projections";

/// What the reader always leaves out: `goorm.Limitations` in the Go SDK, which a test keeps equal.
const LIMITATIONS: [&str; 5] = [
    "The data model the registered structs declare, not a live database: columns come from exported fields and their xorm or gorm tags, and a database type is known only where a tag names it.",
    "Models are those passed to RegisterModel, Sync, Sync2 or AutoMigrate as new(T), &T{} or T{}, with only RegisterModel's for xorm when some file calls it (a direct Sync or Sync2 is then a schema change, such as a migration's); models registered from a slice, a variable or another module aren't found, and are listed in metadata.unresolved when the call names them.",
    "Tables are named by a TableName() method that returns a string literal, else by the ORM's naming: xorm's mapper as SetMapper configures it (SnakeMapper by default), GORM's pluralized snake case (singular with SingularTable). Table prefixes and custom naming strategies aren't applied.",
    "xorm declares no foreign keys, so a <table>_id column is linked to the table it names (or GORM's plural of it), marked inferred (data.inferred, confidence derived); one named otherwise (owner_id for a user) isn't linked. GORM associations' foreign keys are declared.",
    "Embedded structs (xorm extends, GORM's embedded fields and gorm.Model) are read as the table's own columns, and one from another module is listed in metadata.unresolved; any other struct field (an xorm embedded struct without extends, such as a JSON column, or a GORM field tagged with a type or serializer) is one column.",
];

#[cfg(test)]
mod tests;
