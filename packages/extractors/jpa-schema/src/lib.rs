//! JPA schema: the database schema that JPA and Hibernate annotations on Java and Kotlin entity classes describe, read
//! statically with no JDK, no build and no trust.
//!
//! The built-in is composable (see docs/design/built-ins-from-public-parts.md): everything it extracts is the public
//! `projections-extractor-jpa` library, and its extraction is that library's default composition,
//! `extract(cx, defaults())`, as a custom extractor that composes its own conventions on top runs it. This crate only
//! describes it.

use anyhow::Result;
use projections_extractor_jpa::{NAMING_JPA, NAMING_SPRING_BOOT, defaults, extract};
use projections_extractor_sdk::{Context, Descriptor, Trust};
use serde_json::{Value, json};

pub use projections_extractor_jpa::{declares_entity, discovers};

pub const ID: &str = "jpa-schema";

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
            "naming": format!("Physical names: {NAMING_JPA} (default) keeps JPA's names; {NAMING_SPRING_BOOT} converts them to snake_case as Spring Boot does"),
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

/// The default composition of the `jpa` library's passes.
pub fn collect(cx: &Context) -> Result<Value> {
    extract(cx, defaults())
}
