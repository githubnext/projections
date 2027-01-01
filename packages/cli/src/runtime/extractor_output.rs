//! What an extractor wrote to stdout, read once: the Engine's strict parser reads the JSON, the runner lifts off the
//! names the extractor protocol reserves beside an extraction (docs/contracts/extractors.md#failures-and-warnings), and
//! the Engine normalizes the rest as the extraction. Reading the parsed object rather than the text means a key however
//! it is spelled (`"warn\u0069ngs"`) is the same key.

use anyhow::{Result, anyhow};
use projections_extractor_sdk::{Diagnostic, launch::Started};
use serde_json::{Value, json};

/// The report of an extractor that failed, a top-level name the extractor protocol reserves (as it does `warnings` and
/// `started`, which travel beside a successful extraction): an extractor writes it only when it exits nonzero, and no extraction, in any
/// schema, has a field of either name.
const FAILURE: &str = "failure";

/// The extraction a successful extractor wrote to `stdout`, normalized by the Engine, and the warnings it reported beside
/// it; the programs it reported it started (`started`) go in `started` as soon as they're read, whatever the Engine
/// says of the rest. Fails as the Engine's `decode` does (`Engine rejected input: [...]`) for output it rejects, and
/// for output carrying a failure report though the extractor succeeded.
pub(super) fn read(stdout: &str, started: &mut Vec<Started>) -> Result<(Value, Vec<Diagnostic>)> {
    if stdout.len() > projections_engine::MAX_EXTRACTION_BYTES {
        return Err(rejected(projections_engine::fail(
            "extraction-size-limit",
            "/json",
            &format!(
                "Extractor JSON exceeds {} MiB",
                projections_engine::MAX_EXTRACTION_BYTES / (1024 * 1024)
            ),
        )));
    }
    let mut value = projections_engine::parse_json(stdout).map_err(rejected)?;
    let mut warnings = Vec::new();
    if let Some(object) = value.as_object_mut() {
        started.extend(projections_extractor_sdk::launch::take_started(object));
        if object.contains_key(FAILURE) {
            return Err(rejected(projections_engine::fail(
                "failure-report-on-success",
                "/failure",
                "The extractor exited successfully but wrote a failure report: `failure` is reserved for one that fails, exiting nonzero",
            )));
        }
        warnings = projections_extractor_sdk::take_warnings(object);
    }
    let extraction = projections_engine::normalize(&value, "").map_err(rejected)?;
    Ok((extraction, warnings))
}

/// The Engine's diagnostics as the error its `decode` operation gives, which `crate::diagnostics` reads back.
fn rejected(failure: projections_engine::Failure) -> anyhow::Error {
    let diagnostics: Vec<Value> = failure
        .into_iter()
        .map(|diagnostic| json!({"severity": "error", "code": diagnostic.code, "path": diagnostic.path, "message": diagnostic.message}))
        .collect();
    anyhow!("Engine rejected input: {}", Value::Array(diagnostics))
}

#[cfg(test)]
mod tests {
    use super::read;

    const EXTRACTION: &str =
        r#""protocolVersion":0,"schema":"graph/v0","entities":[{"id":"a","kind":"flag","label":"a"}],"relationships":[]"#;

    #[test]
    fn warnings_are_lifted_off_the_parsed_object_however_their_key_is_spelled() {
        for key in ["warnings", r"warn\u0069ngs", r"\u0077arnings"] {
            let stdout = format!(r#"{{{EXTRACTION},"{key}":[{{"message":"Deprecated flag","path":"flags.txt","line":2}}]}}"#);
            let (extraction, warnings) = read(&stdout, &mut Vec::new()).unwrap_or_else(|error| panic!("{key}: {error:#}"));
            assert_eq!(warnings.len(), 1, "{key}");
            assert_eq!(warnings[0].to_string(), "flags.txt:2: Deprecated flag");
            assert!(extraction.get("warnings").is_none(), "{extraction}");
            assert_eq!(extraction["entities"][0]["id"], "a");
        }
    }

    #[test]
    fn the_programs_an_extractor_started_are_lifted_off_even_when_the_engine_rejects_the_rest() {
        let started = r#""started":[{"program":"/usr/bin/git","purpose":"Reading the revision with Git","outcome":"exited","exitCode":0}]"#;
        let mut read_started = Vec::new();
        let (extraction, _) = read(&format!("{{{EXTRACTION},{started}}}"), &mut read_started).unwrap();
        assert!(extraction.get("started").is_none(), "{extraction}");
        assert_eq!(read_started.len(), 1);
        assert_eq!(read_started[0].program, "/usr/bin/git");
        let mut read_started = Vec::new();
        read(
            &format!(r#"{{"protocolVersion":0,"schema":"graph/v0","entities":7,{started}}}"#),
            &mut read_started,
        )
        .unwrap_err();
        assert_eq!(read_started.len(), 1);
    }

    #[test]
    fn a_reserved_name_is_never_an_extractions_field() {
        // A failure report is for a failed run, however its key is spelled.
        let error = read(&format!(r#"{{{EXTRACTION},"f\u0061ilure":{{"summary":"x"}}}}"#), &mut Vec::new()).unwrap_err();
        assert!(format!("{error:#}").contains("failure-report-on-success"), "{error:#}");
        // Output the Engine rejects is rejected as `decode` rejects it, its diagnostics read back.
        let error = read(
            r#"{"protocolVersion":0,"schema":"graph/v0","entities":[],"relationships":[],"a":1,"a":2}"#,
            &mut Vec::new(),
        )
        .unwrap_err();
        assert!(crate::diagnostics::engine_diagnostics(&error).is_some(), "{error:#}");
        // The Engine has no extraction field of either reserved name, so lifting them off takes nothing from one.
        for name in ["warnings", "failure", "started"] {
            let extraction = serde_json::from_str(&format!(r#"{{{EXTRACTION},"{name}":[]}}"#)).unwrap();
            assert!(projections_engine::normalize(&extraction, "").is_err(), "{name}");
        }
    }
}
