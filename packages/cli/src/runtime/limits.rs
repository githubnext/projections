//! How large one extraction may be: what its extractor may write to stdout and
//! how many entities it may hold. A definition raises either with
//! `execution.maxOutputBytes` or `execution.maxEntities`, up to the Engine's
//! hard ceilings, which bound the memory a CLI, comparator or host spends on one
//! extraction. Helper and tool output on stderr is never limited: the runner
//! keeps its end and writes the rest to the run's log.

use std::path::PathBuf;

use anyhow::{Result, bail};
use serde_json::{Value, json};

/// What an extractor may write to stdout unless its definition says otherwise.
pub const DEFAULT_OUTPUT_BYTES: u64 = 64 * 1024 * 1024;
/// The most `execution.maxOutputBytes` may allow: the Engine's ceiling.
pub const MAX_OUTPUT_BYTES: u64 = projections_engine::MAX_EXTRACTION_BYTES as u64;
/// How many entities an extraction may hold unless its definition says otherwise.
pub const DEFAULT_ENTITIES: u64 = 50_000;
/// The most `execution.maxEntities` may allow: the Engine's ceiling.
pub const MAX_ENTITIES: u64 = projections_engine::MAX_ENTITIES as u64;

/// How much memory a built-in extractor's own process may hold, unless [`MEMORY_VARIABLE`] says otherwise: far above
/// any built-in's peak on its fixtures (measured in docs/runner/execution.md), and below what a developer machine or a CI
/// runner has, so a runaway one (a convention's hook, say) fails its extraction rather than the machine.
pub const DEFAULT_EXTRACTOR_MEMORY_BYTES: u64 = 4 * 1024 * 1024 * 1024;
/// The environment variable that sets [`DEFAULT_EXTRACTOR_MEMORY_BYTES`]'s ceiling, in bytes.
pub const MEMORY_VARIABLE: &str = "PROJECTIONS_EXTRACTOR_MEMORY_BYTES";

/// How much memory a built-in extractor's own process may hold, and how to change it: [`MEMORY_VARIABLE`], else
/// [`DEFAULT_EXTRACTOR_MEMORY_BYTES`]. The tools it starts aren't counted.
pub fn extractor_memory() -> Result<(u64, String)> {
    match std::env::var(MEMORY_VARIABLE) {
        Ok(value) => {
            let bytes: u64 = value
                .trim()
                .parse()
                .ok()
                .filter(|bytes| *bytes > 0)
                .ok_or_else(|| anyhow::anyhow!("{MEMORY_VARIABLE} must be a positive number of bytes, not {value:?}"))?;
            Ok((bytes, format!("as {MEMORY_VARIABLE} sets")))
        }
        Err(_) => Ok((
            DEFAULT_EXTRACTOR_MEMORY_BYTES,
            format!("by default; {MEMORY_VARIABLE} raises it, in bytes"),
        )),
    }
}

/// What the extractor may write to stdout: the definition's
/// `execution.maxOutputBytes`, else [`DEFAULT_OUTPUT_BYTES`], never over
/// [`MAX_OUTPUT_BYTES`].
pub fn output_bytes(definition: &Value) -> u64 {
    definition["execution"]["maxOutputBytes"]
        .as_u64()
        .unwrap_or(DEFAULT_OUTPUT_BYTES)
        .clamp(1, MAX_OUTPUT_BYTES)
}

/// How many entities the extraction may hold: the definition's
/// `execution.maxEntities`, else [`DEFAULT_ENTITIES`], never over [`MAX_ENTITIES`].
pub fn entities(definition: &Value) -> u64 {
    definition["execution"]["maxEntities"]
        .as_u64()
        .unwrap_or(DEFAULT_ENTITIES)
        .clamp(1, MAX_ENTITIES)
}

/// `bytes` for people: `64 MiB`, `1.5 MiB`, `812 KiB`, `96 bytes`.
pub fn size_text(bytes: u64) -> String {
    const MIB: u64 = 1024 * 1024;
    match bytes {
        _ if bytes >= MIB && bytes.is_multiple_of(MIB) => format!("{} MiB", bytes / MIB),
        _ if bytes >= MIB => format!("{:.1} MiB", bytes as f64 / MIB as f64),
        _ if bytes >= 1024 => format!("{} KiB", bytes / 1024),
        _ => format!("{bytes} bytes"),
    }
}

/// Where a limit comes from, for its error: `execution.maxEntities is 1000`, or
/// `the default; execution.maxEntities raises it`.
fn source(definition: &Value, setting: &str) -> String {
    match definition["execution"][setting].as_u64() {
        Some(value) => format!("execution.{setting} is {value}"),
        None => format!("the default; execution.{setting} raises it"),
    }
}

/// Why the extractor's stdout was refused: it wrote `written` bytes (or, when
/// `None`, more than the ceiling) against the definition's limit.
pub fn output_error(definition: &Value, written: Option<u64>) -> String {
    let limit = output_bytes(definition);
    let fix = "narrow what the projection extracts (its inputs or execution.scope) or split it into several";
    match written {
        Some(written) if written <= MAX_OUTPUT_BYTES => format!(
            "The extractor wrote {written} bytes ({}) to stdout, more than its limit of {limit} bytes ({}, {}): set execution.maxOutputBytes to at least {written} (it may be up to {MAX_OUTPUT_BYTES}, {})",
            size_text(written),
            size_text(limit),
            source(definition, "maxOutputBytes"),
            size_text(MAX_OUTPUT_BYTES)
        ),
        _ => format!(
            "The extractor wrote more than {MAX_OUTPUT_BYTES} bytes ({}) to stdout, the most execution.maxOutputBytes may allow: {fix}",
            size_text(MAX_OUTPUT_BYTES)
        ),
    }
}

/// Why an extraction of `count` entities is refused, if it is.
pub fn entities_error(definition: &Value, count: u64) -> Option<String> {
    let limit = entities(definition);
    (count > limit).then(|| {
        if count > MAX_ENTITIES {
            format!(
                "The extraction has {count} entities, more than the {MAX_ENTITIES} execution.maxEntities may allow: narrow what the projection extracts (its inputs or execution.scope) or split it into several"
            )
        } else {
            format!(
                "The extraction has {count} entities, more than its limit of {limit} ({}): set execution.maxEntities to at least {count} (it may be up to {MAX_ENTITIES})",
                source(definition, "maxEntities")
            )
        }
    })
}

/// Holds a supplied extraction (extractor output from a file, or a saved one
/// edited by hand) to `definition`'s limits, as one its extractor wrote is held:
/// its entities and, for extractor output, the bytes it was `written` in.
pub(super) fn supplied(definition: &Value, extraction: &Value, written: Option<u64>) -> Result<()> {
    if let Some(written) = written.filter(|written| *written > output_bytes(definition)) {
        bail!(output_error(definition, Some(written)));
    }
    let count = extraction["entities"].as_array().map_or(0, Vec::len) as u64;
    if let Some(message) = entities_error(definition, count) {
        bail!(message);
    }
    Ok(())
}

/// How many extraction logs the cache keeps, the latest.
const KEPT_LOGS: usize = 32;

/// An extractor that wrote more to stdout than its definition allows is told
/// how much it wrote and which setting to raise.
pub(super) fn output_advice(definition: &Value, error: anyhow::Error) -> anyhow::Error {
    match error.downcast::<super::ProcessFailure>() {
        Ok(mut failure) => {
            if let Some(written) = failure.overflow {
                failure.message = output_error(definition, written);
            }
            failure.into()
        }
        Err(error) => error,
    }
}

/// A warning an extractor reported, as a limitation of its extraction.
pub(super) fn warned(warning: &projections_extractor_sdk::Diagnostic) -> String {
    format!("The extractor warned: {warning}")
}

/// `warnings` among an extraction document's limitations.
pub(super) fn record_warnings(document: &mut Value, warnings: &[projections_extractor_sdk::Diagnostic]) {
    if let Some(limitations) = document["provenance"]["limitations"].as_array_mut() {
        limitations.extend(warnings.iter().map(|warning| json!(warned(warning))));
    }
}

/// The extraction the extractor wrote, read by the Engine ([`super::extractor_output`]) with its warnings, within the
/// definition's entity limit; an extraction over it says which setting to raise.
pub(super) fn decode(definition: &Value, stdout: &str) -> Result<(Value, Vec<projections_extractor_sdk::Diagnostic>)> {
    let (extraction, warnings) = super::extractor_output::read(stdout).map_err(|error| entities_advice(definition, error))?;
    let count = extraction["entities"].as_array().map_or(0, Vec::len) as u64;
    if let Some(message) = entities_error(definition, count) {
        bail!(message);
    }
    Ok((extraction, warnings))
}

/// An extraction the Engine rejected for having more entities than it allows, as the setting that raises the limit;
/// any other rejection as it is.
fn entities_advice(definition: &Value, error: anyhow::Error) -> anyhow::Error {
    let diagnostics = crate::diagnostics::engine_diagnostics(&error).unwrap_or_default();
    let entities = diagnostics
        .iter()
        .find(|diagnostic| diagnostic["code"] == "entity-limit" && diagnostic["path"] == "/entities");
    // "Collection has N items, more than the M allowed"
    let count = entities.and_then(|diagnostic| {
        diagnostic["message"]
            .as_str()?
            .strip_prefix("Collection has ")?
            .split(' ')
            .next()?
            .parse()
            .ok()
    });
    match count.and_then(|count| entities_error(definition, count)) {
        Some(message) => anyhow::anyhow!(message),
        None => error,
    }
}

/// A new log for an extraction of `definition`'s stderr, in this runner's
/// cache (`logs/`), which keeps the latest [`KEPT_LOGS`]; `None` without a cache.
pub(super) fn extraction_log(runner: &super::Runner, definition: &Value) -> Option<PathBuf> {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let directory = runner.cache_base().ok()?.join("logs");
    crate::cache::private_directory(&directory).ok()?;
    let mut logs: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(&directory)
        .ok()?
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|extension| extension == "log"))
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .collect();
    logs.sort();
    for (_, old) in logs.iter().rev().skip(KEPT_LOGS - 1) {
        let _ = std::fs::remove_file(old);
    }
    let id: String = definition["id"]
        .as_str()
        .unwrap_or("extraction")
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' {
                character
            } else {
                '_'
            }
        })
        .collect();
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let next = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    Some(directory.join(format!("{id}-{seconds}-{}-{next}.log", std::process::id())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_definition_raises_its_limits_up_to_the_ceilings() {
        let default = json!({"id": "x"});
        assert_eq!((output_bytes(&default), entities(&default)), (64 * 1024 * 1024, 50_000));
        let raised = json!({"execution": {"maxOutputBytes": 100_000_000, "maxEntities": 120_000}});
        assert_eq!((output_bytes(&raised), entities(&raised)), (100_000_000, 120_000));
        let over = json!({"execution": {"maxOutputBytes": u64::MAX, "maxEntities": u64::MAX}});
        assert_eq!((output_bytes(&over), entities(&over)), (MAX_OUTPUT_BYTES, MAX_ENTITIES));
    }

    #[test]
    fn each_limit_error_names_its_setting_and_the_value_needed() {
        let default = json!({"id": "x"});
        let message = output_error(&default, Some(70_000_000));
        assert!(
            message.contains("wrote 70000000 bytes (66.8 MiB)")
                && message.contains("limit of 67108864 bytes (64 MiB, the default; execution.maxOutputBytes raises it)")
                && message.contains("set execution.maxOutputBytes to at least 70000000"),
            "{message}"
        );
        let message = output_error(&default, None);
        assert!(message.contains("more than 134217728 bytes (128 MiB)"), "{message}");
        let set = json!({"execution": {"maxEntities": 1000}});
        let message = entities_error(&set, 1500).unwrap();
        assert!(
            message.contains("1500 entities, more than its limit of 1000 (execution.maxEntities is 1000)")
                && message.contains("set execution.maxEntities to at least 1500"),
            "{message}"
        );
        assert_eq!(entities_error(&set, 1000), None);
        let message = entities_error(&default, 300_000).unwrap();
        assert!(
            message.contains("more than the 250000 execution.maxEntities may allow"),
            "{message}"
        );
    }
}
