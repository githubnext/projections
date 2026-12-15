//! JPA schema.
//!
//! Reads the database schema that JPA (`javax.persistence` or
//! `jakarta.persistence`) and Hibernate annotations on Java and Kotlin entity
//! classes describe, statically: the sources are parsed by this crate's own
//! skimming parser, so extraction needs no JDK, no build and no trust. The
//! mapping follows the JPA specification's defaults as Hibernate applies them;
//! what a running persistence unit adds beyond the annotations (XML mappings,
//! custom naming strategies, dialect types) is outside it, and the metadata says
//! so.

mod emit;
mod index;
mod jpa;
mod lex;
mod map;
mod model;
mod naming;
mod parse;
mod sources;
mod syntax;

use anyhow::{Context as _, Result};
use index::{Index, Source};
use naming::Naming;
use projections_extractor_sdk::{Context, Descriptor, Trust, database_extraction, pre_exported_schema, strings};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub const ID: &str = "jpa-schema";

/// The largest source file read, in bytes.
const MAX_SOURCE: usize = 32 * 1024 * 1024;

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "JPA schema",
        description: "JPA and Hibernate entities in Java and Kotlin sources: tables, columns, keys, indexes, foreign keys and join tables",
        schema: "database/v0",
        renderer: "database",
        trust: Trust::None,
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({
            "sources":"Java or Kotlin files, folders or globs to scan; otherwise every .java and .kt file outside test sources",
            "exclude":"Globs of sources to leave out",
            "naming":"Physical names: jpa (default) keeps JPA's names; spring-boot converts them to snake_case as Spring Boot does",
            "snapshot":"Pre-exported effective schema",
        }),
        template_inputs: None,
        template_execution: None,
        detects: &["**/*.java", "**/*.kt"],
    }
}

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

const LIMITATIONS: [&str; 7] = [
    "Read statically from the annotations in the scanned sources, not from a running persistence unit or a live database: orm.xml and other XML mappings, programmatic configuration and schema migrations are not read.",
    "Physical names follow JPA's defaults or Spring Boot's snake_case naming (inputs.naming); a custom PhysicalNamingStrategy or ImplicitNamingStrategy is not applied.",
    "Column types are the declared Java or Kotlin types; dialect-specific SQL types are not inferred, and databaseType is only a declared columnDefinition.",
    "Field access only: mapping annotations on getters (property access) are not read, and a Kotlin @get: target is ignored.",
    "Not modeled: @SecondaryTable, @OrderColumn and map key columns, @MapsId, @Any, Hibernate @NaturalId and @Check, Bean Validation beyond @NotNull, collections inside an embeddable collection element, and generated constraint names.",
    "Types, superclasses and constants are resolved only among the scanned sources; what they don't declare is listed in metadata.unresolved.",
    "Annotation arguments are evaluated from literals and declared constants, with + on strings and integers and Kotlin templates of constant names; an argument evaluated any other way is listed in metadata.unresolved and JPA's default applies.",
];

/// Whether `source` may hold a JPA mapping: it names the persistence package.
fn mentions_persistence(source: &str) -> bool {
    source.contains("javax.persistence") || source.contains("jakarta.persistence")
}

/// Whether the extractor scans `path` when its inputs don't select sources: a
/// `.java` or `.kt` file outside test source sets.
pub fn discovers(path: &str) -> bool {
    sources::discovered(path)
}

/// Whether a Java or Kotlin source (by its `path`'s extension) declares a JPA
/// `@Entity` class: what `projections explore` proposes this extractor for.
pub fn declares_entity(path: &str, source: &str) -> bool {
    if !source.contains("Entity") || !mentions_persistence(source) {
        return false;
    }
    let Ok(unit) = parse::parse(source, path, path.ends_with(".kt")) else {
        return false;
    };
    // Each declaration with the types enclosing it, whose names its annotations see.
    let mut pending: Vec<(&syntax::TypeDecl, Vec<&syntax::TypeDecl>)> = unit.types.iter().map(|decl| (decl, Vec::new())).collect();
    while let Some((decl, outer)) = pending.pop() {
        let local = |name: &str| jpa::in_scope(&unit, &outer, name);
        let names = jpa::Names {
            unit: &unit,
            local: &local,
        };
        if jpa::find(names, &decl.annotations, jpa::Family::Persistence, "Entity", false).is_some() {
            return true;
        }
        let mut scope = outer.clone();
        scope.push(decl);
        pending.extend(decl.nested.iter().map(|nested| (nested, scope.clone())));
    }
    false
}

/// Parses the sources, given as repository-relative paths and contents. A file
/// that doesn't parse fails the extraction when it names the persistence
/// package, and is otherwise skipped: it can only hold enums and constants.
fn parsed(sources: &[(String, String)]) -> Result<Vec<Source>> {
    let mut parsed = Vec::new();
    for (path, text) in sources {
        match parse::parse(text, path, path.ends_with(".kt")) {
            Ok(unit) => parsed.push(Source { path: path.clone(), unit }),
            Err(error) if mentions_persistence(text) => return Err(error).context("Invalid JPA source"),
            Err(_) => {}
        }
    }
    Ok(parsed)
}

/// The `database/v0` extraction of the sources' JPA mappings, with physical names by `naming`. Its `presence` is the
/// extractor's to report, from the subject it checked ([`collect`]).
pub fn extract(sources: &[(String, String)], naming: &str) -> Result<Value> {
    let naming = Naming::from_input(Some(&json!(naming)))?;
    let parsed = parsed(sources)?;
    let index = Index::new(&parsed);
    let schema = map::Mapper::map(&index, naming);
    let (entities, relationships) = emit::emit(&schema, &parsed);
    let mut files = BTreeSet::new();
    for table in &schema.tables {
        files.insert(table.span.file);
        files.extend(table.columns.iter().map(|column| column.span.file));
    }
    files.extend(schema.enums.values().map(|enumeration| enumeration.span.file));
    let paths: Vec<&str> = files.into_iter().map(|file| parsed[file].path.as_str()).collect();
    let mut metadata = json!({
        "framework": "jpa",
        "authority": "JPA annotations in Java and Kotlin sources, parsed by Projections",
        "naming": naming.as_str(),
        "sources": paths,
        "limitations": LIMITATIONS,
    });
    if !schema.unresolved.is_empty() {
        metadata["unresolved"] = json!(schema.unresolved);
    }
    Ok(json!({
        "protocolVersion": 0,
        "schema": "database/v0",
        "entities": entities,
        "relationships": relationships,
        "metadata": metadata,
    }))
}

pub fn collect(cx: &Context) -> Result<Value> {
    let definition = cx.definition();
    let inputs = &definition["inputs"];
    if inputs.get("snapshot").is_some() {
        return pre_exported_schema(cx, definition);
    }
    let naming = Naming::from_input(inputs.get("naming"))?;
    let files = cx.files()?;
    let sources = sources::select(cx, files, inputs)?
        .into_iter()
        .map(|file| {
            // A source in a legacy encoding still parses: its identifiers and annotations are ASCII.
            let bytes = cx.read_bytes(&file, MAX_SOURCE)?;
            Ok((file, String::from_utf8_lossy(&bytes).into_owned()))
        })
        .collect::<Result<Vec<_>>>()?;
    let extraction = extract(&sources, naming.as_str())?;
    if inputs.get("sources").is_none() {
        // Discovered, the subject is the sources that declare an entity: a revision without one (before the
        // application had any) is absent, and the globs it looked for are its missing inputs.
        let declaring: Vec<String> = match extraction["entities"].as_array().is_some_and(|items| !items.is_empty()) {
            true => strings(&extraction["metadata"]["sources"], "metadata.sources")?,
            false => Vec::new(),
        };
        cx.subject_matches_any(&sources::DISCOVERED, &declaring)?;
    }
    database_extraction(extraction)
}

#[cfg(test)]
mod tests;
