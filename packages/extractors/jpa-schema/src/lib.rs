//! JPA schema: the database schema that JPA and Hibernate annotations on Java and Kotlin entity classes describe, read
//! from the sources as text, with no build and no trust.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md): everything it extracts is the public
//! `jpa` Java library (`packages/extractors/sdk-java/jpa`), and the program it runs, `cmd/jpa-schema` in the Java SDK, is
//! that library's default composition, `JpaSchema.run(JpaSchema::defaults)`, as a custom extractor that composes its
//! own conventions on top runs it. This crate only describes it, checks its inputs (with the library's checks and words,
//! which the program makes again), reads a pre-exported snapshot, and starts that program with the machine's Java,
//! outside the repository ([`run_machine_program`]). The program reads the repository's sources as text, running none of
//! its code, so the built-in needs no `--trust`.

mod detection;

use anyhow::Result;
use projections_extractor_java_support::{JAVA, Program, run_machine_program};
use projections_extractor_sdk::{Context, Descriptor, Diagnostic, Failed, Trust, database_extraction, fail, globs, input, strings, text};
use serde_json::{Value, json};

pub use detection::{declares_entity, discovers};

pub const ID: &str = "jpa-schema";

/// The schema every extraction has.
pub const SCHEMA: &str = "database/v0";

/// `inputs.naming`'s default: JPA's own physical names.
pub const NAMING_JPA: &str = "jpa";

/// `inputs.naming` for Spring Boot's: snake_case.
pub const NAMING_SPRING_BOOT: &str = "spring-boot";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "JPA schema",
        description: "JPA and Hibernate entities in Java and Kotlin sources: tables, columns, keys, indexes, foreign keys and join tables",
        schema: SCHEMA,
        renderer: "database",
        trust: Trust::None,
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({
            "sources":"Java or Kotlin files, folders or globs to scan; otherwise every .java and .kt file outside test sources",
            "exclude":"Globs of sources to leave out",
            "naming": format!("Physical names: {NAMING_JPA} (default) keeps JPA's names; {NAMING_SPRING_BOOT} converts them to snake_case as Spring Boot does"),
            "snapshot":"Pre-exported effective schema",
        }),
        template_inputs: None,
        template_execution: None,
        detects: &["**/*.java", "**/*.kt"],
    }
}

/// Its program runs with the machine's Java and reads the sources as text, never running the repository's code, and a
/// snapshot is read: none needs trust.
pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let mut sources = globs(inputs, &["sources"]);
    if sources.is_empty() {
        sources = under(".", &["**/*.java", "**/*.kt"]);
    }
    named_or(inputs, &["snapshot"], sources)
}

/// The programs this extractor runs with `inputs`, which `projections doctor` and `explore` check are installed: the
/// machine's Java, which runs its program, unless it reads a snapshot.
pub fn programs(inputs: &Value) -> Vec<projections_extractor_sdk::Program> {
    if inputs.get("snapshot").is_some() {
        return Vec::new();
    }
    vec![projections_extractor_sdk::Program::fixed(JAVA, INSTALL_JAVA)]
}

/// What to do without Java, as `projections doctor` says it.
const INSTALL_JAVA: &str = "install a JDK or JRE 17 or newer (https://adoptium.net) on PATH, outside the repository, which runs the built-in's program";

/// The built-in's program (`packages/extractors/sdk-java/cmd/jpa-schema`), which runs the `jpa` library's
/// `JpaSchema.defaults()`.
const PROGRAM: Program = Program {
    id: ID,
    jar: "projections-jpa-schema.jar",
    schema: SCHEMA,
};

/// The extraction of the schema the definition `cx` runs maps, drawn by its program, or a pre-exported snapshot as it
/// is, which needs no Java.
pub fn collect(cx: &Context) -> Result<Value> {
    match read(cx.definition())? {
        Some(snapshot) => pre_exported(cx, &snapshot),
        // Interim, until the Java extractors publish to Maven Central (.decisions/0063-java-extractors-bundled-until-maven-central.md).
        None => database_extraction(run_machine_program(cx, &PROGRAM)?),
    }
}

/// What `inputs.sources` and each of its selections are called in messages.
const SOURCES: &str = "JPA sources";

/// What `inputs.exclude` and each of its globs are called in messages.
const EXCLUDE: &str = "JPA exclude";

/// The summary of an `inputs.snapshot` that isn't a file.
const SNAPSHOT: &str = "inputs.snapshot isn't a file: set it to the schema snapshot's path, relative to the project";

/// The summary of a snapshot that can't be read as an exported extraction.
const UNREADABLE: &str = "The schema snapshot can't be read: fix the file inputs.snapshot names, or export it again";

/// The summary of an `inputs.sources` that isn't a list of selections.
const INVALID_SOURCES: &str = "inputs.sources isn't a list of sources: set it to Java or Kotlin files, folders or globs";

/// The summary of an `inputs.exclude` that isn't a list of globs.
const INVALID_EXCLUDE: &str = "inputs.exclude isn't a list of globs: set it to globs of the sources to leave out";

/// The snapshot the definition's inputs name, if they name one, once they are checked as the library checks them
/// (`JpaSchemaOptions.read`), failing as it does: `inputs.snapshot` alone when it's given, else `inputs.naming`,
/// `inputs.exclude`, then `inputs.sources`. So an invalid input fails the same way without Java. A selection that may
/// leave the project (`..`, or an absolute path) is refused as an invalid input too, before the program would refuse
/// it as it reads.
fn read(definition: &Value) -> Result<Option<String>> {
    let inputs = &definition["inputs"];
    if inputs.get("snapshot").is_some() {
        let snapshot = input(definition, "snapshot", None).map_err(|error| invalid(SNAPSHOT, &error))?;
        return Ok(Some(snapshot.to_owned()));
    }
    match inputs.get("naming").map(Value::as_str) {
        None | Some(Some(NAMING_JPA | NAMING_SPRING_BOOT)) => {}
        _ => {
            return Err(fail(
                format!("inputs.naming isn't a naming strategy: set it to {NAMING_JPA} or {NAMING_SPRING_BOOT}"),
                Some(Diagnostic::new(format!(
                    "inputs.naming must be \"{NAMING_JPA}\" or \"{NAMING_SPRING_BOOT}\""
                ))),
            ));
        }
    }
    let exclude = match inputs.get("exclude") {
        Some(value) => strings(value, EXCLUDE).map_err(|error| invalid(INVALID_EXCLUDE, &error))?,
        None => Vec::new(),
    };
    globs(Some(&json!(exclude)), EXCLUDE).map_err(|error| invalid(INVALID_EXCLUDE, &error))?;
    let sources = match inputs.get("sources") {
        Some(Value::String(selection)) => vec![selection.clone()],
        Some(value) => strings(value, SOURCES).map_err(|error| invalid(INVALID_SOURCES, &error))?,
        None => return Ok(None),
    };
    for selection in &sources {
        text(&json!(selection), SOURCES).map_err(|error| invalid(INVALID_SOURCES, &error))?;
    }
    if sources.is_empty() {
        return Err(fail(
            INVALID_SOURCES,
            Some(Diagnostic::new("inputs.sources must name at least one file, folder or glob")),
        ));
    }
    if let Some(outside) = sources.iter().map(|selection| anchor(selection)).find(|anchor| leaves(anchor)) {
        return Err(fail(
            INVALID_SOURCES,
            Some(Diagnostic::new(format!(
                "The anchor {} isn't within the project; name it relative to the project",
                json!(outside)
            ))),
        ));
    }
    Ok(None)
}

/// A selection as the program anchors it: without a leading `./` or a trailing `/`.
fn anchor(selection: &str) -> &str {
    let mut anchor = selection;
    while let Some(rest) = anchor.strip_prefix("./") {
        anchor = rest;
    }
    anchor.trim_end_matches('/')
}

/// Whether `anchor` may leave the project: it's absolute, or has a `..` segment, which the Java SDK refuses in any
/// anchor, even one that comes back into the project.
fn leaves(anchor: &str) -> bool {
    anchor.starts_with('/') || anchor.split('/').any(|segment| segment == "..")
}

/// The pre-exported schema at `snapshot`, as it is; none when the revision doesn't have it (before it was added), which
/// is recorded as a missing input.
fn pre_exported(cx: &Context, snapshot: &str) -> Result<Value> {
    projections_extractor_sdk::pre_exported_snapshot(cx, snapshot).map_err(|error| {
        // A failure added as context is found by the error, not by its chain.
        if error.downcast_ref::<Failed>().is_some() || error.chain().any(|cause| cause.is::<Failed>()) {
            return error;
        }
        fail(UNREADABLE, Some(Diagnostic::new(format!("{error:#}")).at(snapshot, None)))
    })
}

/// The failure of an input that isn't what it must be, for `summary`, `error` its first error.
fn invalid(summary: &str, error: &anyhow::Error) -> anyhow::Error {
    fail(summary, Some(Diagnostic::new(format!("{error:#}"))))
}

#[cfg(test)]
mod tests;
