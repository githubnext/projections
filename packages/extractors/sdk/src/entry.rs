use crate::{Context, Diagnostic, Failed, failure_report, take_warnings};
use anyhow::Result;
use serde_json::Value;
use std::io::Write;
use std::process::ExitCode;

/// Error text stays well inside the runner's 64 KiB stderr bound.
const MAX_ERROR_BYTES: usize = 16 * 1024;

/// Runs an extractor process: reads the request on stdin, calls `collect` and
/// writes its extraction on stdout, or its failure on stderr with a nonzero exit.
///
/// ```no_run
/// use projections_extractor_sdk::{Context, extraction, key, read_source, relationship};
/// use serde_json::json;
///
/// fn main() -> std::process::ExitCode {
///     projections_extractor_sdk::main("flags", |cx: &Context| {
///         let mut entities = vec![];
///         let mut relationships = vec![];
///         for file in cx.files()?.iter().filter(|file| file.ends_with("flags.txt")) {
///             let owner = format!("file:{file}");
///             entities.push(json!({"id": owner, "kind": "file", "label": file}));
///             for flag in read_source(cx.root(), file)?.lines().filter(|line| !line.is_empty()) {
///                 let id = key(&["flag", flag]);
///                 entities.push(json!({"id": id, "kind": "flag", "label": flag}));
///                 relationships.push(relationship("declares", &owner, &id));
///             }
///         }
///         Ok(extraction("graph/v0", entities, relationships, None))
///     })
/// }
/// ```
pub fn main(extractor: &str, collect: impl FnOnce(&Context) -> Result<Value>) -> ExitCode {
    serve(Context::read(extractor), collect)
}

/// [`main`] for a context the caller prepared, for example with its helper
/// directory.
pub fn serve(context: Result<Context>, collect: impl FnOnce(&Context) -> Result<Value>) -> ExitCode {
    let (result, diagnostics, warnings) = match context {
        Ok(cx) => {
            let result = collect(&cx).and_then(|value| with_warnings(&cx, cx.finish(value)?));
            (result, cx.diagnostics(), cx.warnings())
        }
        Err(error) => (Err(error), String::new(), Vec::new()),
    };
    let mut stderr = std::io::stderr().lock();
    let mut stdout = std::io::stdout().lock();
    let code = match result {
        Ok(extraction) => match stdout.write_all(extraction.as_bytes()).and_then(|()| stdout.flush()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        },
        Err(error) => {
            // An extractor that said why it failed ([`crate::fail`]) reports it on stdout, where the runner reads it.
            if let Some(failed) = error.chain().find_map(|cause| cause.downcast_ref::<Failed>()) {
                let _ = writeln!(stdout, "{}", failure_report(failed, &warnings)).and_then(|()| stdout.flush());
            }
            // The failure comes first: runners show the beginning of stderr.
            let _ = writeln!(stderr, "{}", bounded(&format!("{error:#}"), MAX_ERROR_BYTES));
            ExitCode::FAILURE
        }
    };
    let _ = stderr.write_all(diagnostics.as_bytes());
    code
}

/// `extraction` as JSON with the warnings reported while extracting it, its own (a helper's, say) first.
fn with_warnings(cx: &Context, mut extraction: Value) -> Result<String> {
    if let Some(object) = extraction.as_object_mut() {
        for warning in take_warnings(object) {
            cx.warn(warning);
        }
        let warnings = cx.warnings();
        if !warnings.is_empty() {
            object.insert("warnings".to_owned(), warnings.iter().map(Diagnostic::json).collect());
        }
    }
    Ok(serde_json::to_string(&extraction)?)
}

/// `text`, cut at `maximum` bytes with a marker.
fn bounded(text: &str, maximum: usize) -> String {
    if text.len() <= maximum {
        return text.to_owned();
    }
    let mut end = maximum;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n[truncated]\n", &text[..end])
}
