//! The Rust SDK's conformance driver (docs/contracts/extractors.md#conformance): reads one case, `{"family", "case"}`,
//! on stdin and writes `{"value"}` or `{"error"}` on stdout. A protocol case runs as an extractor does, through
//! [`serve`] in a process of its own with the request on stdin, so its extraction, failure report and exit are the entry
//! point's.

use anyhow::{Context as _, Result, bail};
use projections_extractor_sdk::{
    Basis, Context, Diagnostic, Failure, Generations, canonical_json, contract, fail, path, project_path, schema, serve, slashed,
    spawn_bounded, windows_reason,
};
use serde_json::{Map, Value, json};
use std::io::{Read, Write};
use std::process::{Command, ExitCode, Stdio};

const CASE: &str = "PROJECTIONS_CONFORMANCE_CASE";

fn main() -> ExitCode {
    if std::env::args().any(|argument| argument == "--extract") {
        let case: Value = serde_json::from_str(&std::env::var(CASE).unwrap_or_default()).unwrap_or_default();
        return serve(Context::read("conformance"), |cx| extract(cx, &case));
    }
    let mut input = String::new();
    let answer = match std::io::stdin()
        .read_to_string(&mut input)
        .map_err(anyhow::Error::from)
        .and_then(|_| answer(&input))
    {
        Ok(value) => json!({"value": value}),
        Err(error) => json!({"error": format!("{error:#}")}),
    };
    let _ = std::io::stdout().write_all(answer.to_string().as_bytes());
    ExitCode::SUCCESS
}

fn answer(input: &str) -> Result<Value> {
    let given: Value = serde_json::from_str(input)?;
    let case = &given["case"];
    match given["family"].as_str().unwrap_or_default() {
        "protocol" => protocol(case),
        "round-trip" => round_trip(case),
        "files" => files(case),
        "canonical" => Ok(Value::from(canonical_json(&case["value"])?)),
        "generations" => generations(case),
        // The SDK's message, without the operating system's words for the cause it wraps.
        "paths" => paths(case).map_err(|error| anyhow::anyhow!("{error}")),
        "processes" => processes(case).map_err(|error| anyhow::anyhow!("{error}")),
        "contract" => contract_value(case["name"].as_str().unwrap_or_default()),
        "tokens" => tokens(case),
        family => bail!("this driver has no family {family}"),
    }
}

/// A protocol case, run as an extractor runs: its stdout's value, its failure report, or its error.
fn protocol(case: &Value) -> Result<Value> {
    let input = match case.get("stdinText").and_then(Value::as_str) {
        Some(text) => text.to_owned(),
        None => case["stdin"].to_string(),
    };
    let mut child = Command::new(std::env::current_exe()?)
        .arg("--extract")
        .env(CASE, case.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child.stdin.take().context("no stdin")?.write_all(input.as_bytes())?;
    let output = child.wait_with_output()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    // A failure report comes with exit status 1; anything else that writes exits with 0.
    let expected = if case.get("fail").is_some() { 1 } else { 0 };
    if output.status.code() == Some(expected) && !stdout.is_empty() {
        return Ok(serde_json::from_str(&stdout)?);
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    bail!("{}", stderr.lines().next().unwrap_or("the extractor failed without a message"))
}

/// What the extractor does with a protocol case: answer its accessors, its checks, or report its warnings and fail or
/// write its extraction.
fn extract(cx: &Context, case: &Value) -> Result<Value> {
    if let Some(accessors) = case["accessors"].as_array() {
        let mut values = Map::new();
        for name in accessors.iter().filter_map(Value::as_str) {
            values.insert(name.to_owned(), accessor(cx, name)?);
        }
        return Ok(Value::Object(values));
    }
    let mut checked = vec![];
    for check in case["checks"].as_array().map(Vec::as_slice).unwrap_or_default() {
        let argument = check[1].as_str().unwrap_or_default();
        checked.push(Value::Bool(match check[0].as_str().unwrap_or_default() {
            "subjectExists" => cx.subject_exists(argument)?,
            "subjectMatches" => cx.subject_matches(argument, cx.files()?)?,
            other => bail!("no check {other}"),
        }));
    }
    for warning in case["warnings"].as_array().map(Vec::as_slice).unwrap_or_default() {
        cx.warn(diagnostic(warning)?);
    }
    if let Some(failure) = case["fail"].as_array() {
        let summary = failure[0].as_str().unwrap_or_default();
        return Err(fail(summary, failure.get(1).map(diagnostic).transpose()?));
    }
    match case.get("result") {
        Some(result) => extraction(result),
        None => Ok(Value::Array(checked)),
    }
}

/// A case's warning or first error: a message, or a diagnostic's fields, as the SDK reads one.
fn diagnostic(given: &Value) -> Result<Diagnostic> {
    match given.as_str() {
        Some(message) => Ok(Diagnostic::new(message)),
        None => Diagnostic::from_json(given).context("not a diagnostic: it has no message"),
    }
}

/// An accessor by its TypeScript name.
fn accessor(cx: &Context, name: &str) -> Result<Value> {
    let path = |path: &std::path::Path| Value::from(path.to_string_lossy().into_owned());
    Ok(match name {
        "project" => Value::from(cx.project()),
        "repositoryRoot" => cx.repository_root().map(path).context(no_root())?,
        "root" => cx.directory().map(path).context(no_root())?,
        "checkout" => cx.checkout().map(|checkout| path(&checkout)).unwrap_or(Value::Null),
        "cacheDirectory" => cx.cache_directory().map(|directory| path(&directory)).unwrap_or(Value::Null),
        // The Rust SDK has no accessor for the projection's ID, which isn't a shared concept: the request holds it.
        "id" => cx.request()["projection"]["id"].clone(),
        "definition" => cx.definition().clone(),
        "inputs" => cx.definition().get("inputs").cloned().unwrap_or_else(|| json!({})),
        "upstream" => {
            let names = cx.request()["upstream"]
                .as_object()
                .map(|upstream| upstream.keys().cloned().collect::<Vec<_>>());
            Value::Object(
                names
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|name| Some((name.clone(), cx.upstream(&name)?.clone())))
                    .collect(),
            )
        }
        "trusted" => Value::from(cx.trusted()),
        other => bail!("no accessor {other}"),
    })
}

fn no_root() -> &'static str {
    "This request has no repository.root, so the extractor can't read the examined revision"
}

/// The extraction a case's result describes, built as a Rust extractor builds one and normalized as the SDK
/// normalizes an extraction it holds.
fn extraction(result: &Value) -> Result<Value> {
    let mut fields = result.as_object().cloned().unwrap_or_default();
    let schema = fields.remove("schema").and_then(|schema| schema.as_str().map(str::to_owned));
    let items = |fields: &mut Map<String, Value>, name: &str| -> Vec<Value> {
        match fields.remove(name) {
            Some(Value::Object(keyed)) => keyed
                .into_iter()
                .map(|(id, mut item)| {
                    item["id"] = Value::from(id);
                    item
                })
                .collect(),
            Some(Value::Array(listed)) => listed,
            _ => vec![],
        }
    };
    let entities = items(&mut fields, "entities");
    let relationships = items(&mut fields, "relationships");
    let mut value =
        projections_extractor_sdk::extraction(schema.as_deref().unwrap_or(contract::DEFAULT_SCHEMA), entities, relationships, None);
    // A field the case leaves unset (null) is one a Rust extractor doesn't write.
    for (name, field) in fields.into_iter().filter(|(_, field)| !field.is_null()) {
        value[name] = field;
    }
    Ok(value)
}

/// A request or an extraction, decoded into the SDK's `schema` types and encoded again.
fn round_trip(case: &Value) -> Result<Value> {
    Ok(match case["message"].as_str() {
        Some("request") => serde_json::to_value(serde_json::from_value::<schema::Request>(case["value"].clone())?)?,
        _ => serde_json::to_value(serde_json::from_value::<schema::Extraction>(case["value"].clone())?)?,
    })
}

/// The files of the revision the case's request names.
fn files(case: &Value) -> Result<Value> {
    let cx = Context::new("conformance", case["request"].clone())?;
    Ok(Value::from(cx.files()?.to_vec()))
}

/// A basis from the case's parts (`model` and the parts it names verbatim kept, strings hashed as text and anything
/// else as canonical JSON), its digest and, with a store, the value stored for the case's path.
fn generations(case: &Value) -> Result<Value> {
    let verbatim: Vec<&str> = case["verbatim"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mut basis = Basis::new();
    for (name, part) in case["parts"].as_object().into_iter().flatten() {
        basis = match part {
            _ if name == "model" || verbatim.contains(&name.as_str()) => basis.keep(name, part.as_str().unwrap_or_default())?,
            Value::String(text) => basis.hash(name, text)?,
            _ => basis.hash_json(name, part)?,
        };
    }
    let mut answer = json!({"basis": basis.to_value(), "digest": basis.digest()});
    if let Some(file) = case["request"]["generations"]["file"].as_str() {
        let store = Generations::parse(&std::fs::read_to_string(file)?);
        answer["stored"] = store
            .get(case["path"].as_str().unwrap_or_default(), &basis)
            .cloned()
            .unwrap_or(Value::Null);
    }
    Ok(answer)
}

/// A paths case: a path of the case's root read, a project's path joined, or why Windows can't create a name.
fn paths(case: &Value) -> Result<Value> {
    if let Some(name) = case["windows"].as_str() {
        return Ok(windows_reason(name).map_or(Value::Null, Value::from));
    }
    if let Some(project) = case["project"].as_str() {
        return Ok(Value::from(project_path(project, case["relative"].as_str().unwrap_or_default())?));
    }
    let root = std::path::Path::new(case["root"].as_str().context("no root")?);
    let read = path(
        root,
        case["read"].as_str().unwrap_or_default(),
        case["finalSymlink"].as_bool().unwrap_or_default(),
        case["missing"].as_bool().unwrap_or_default(),
    )?;
    Ok(Value::from(slashed(read.strip_prefix(root)?)))
}

/// A processes case: its tool run with its limit, and what was kept, or what the failed tool said.
fn processes(case: &Value) -> Result<Value> {
    let argv: Vec<String> = serde_json::from_value(case["argv"].clone())?;
    let limit = case["limit"].as_u64().map_or(contract::DEFAULT_STDOUT, |limit| limit as usize);
    match spawn_bounded(&argv, &std::env::temp_dir(), None, &Default::default(), limit) {
        Ok(output) => Ok(json!({"stdout": output.stdout, "stderr": output.stderr})),
        Err(error) => match error.downcast_ref::<Failure>() {
            Some(failure) => Ok(json!({"said": failure.said()})),
            None => Err(error),
        },
    }
}

/// A contract constant by its name in the contract: the value this SDK uses.
fn contract_value(name: &str) -> Result<Value> {
    Ok(match name {
        "protocolVersion" => Value::from(contract::PROTOCOL_VERSION),
        "defaultSchema" => Value::from(contract::DEFAULT_SCHEMA),
        "maxWarnings" => Value::from(contract::MAX_WARNINGS),
        "maxBasisParts" => Value::from(contract::MAX_BASIS_PARTS),
        "maxBasisPartBytes" => Value::from(contract::MAX_BASIS_PART_BYTES),
        "maxRequestBytes" => Value::from(contract::MAX_REQUEST_BYTES),
        "maxUpstreamBytes" => Value::from(contract::MAX_UPSTREAM_BYTES),
        "defaultStdout" => Value::from(contract::DEFAULT_STDOUT),
        "maxStdout" => Value::from(contract::MAX_STDOUT),
        "maxStderr" => Value::from(contract::MAX_STDERR),
        "maxErrorBytes" => Value::from(contract::MAX_ERROR_BYTES),
        other => bail!("this SDK has no constant {other}"),
    })
}

fn tokens(case: &Value) -> Result<Value> {
    let text = case["text"].as_str().unwrap_or_default();
    let version = case["estimator"].as_str().unwrap_or_default();
    let estimate = projections_extractor_sdk::estimate_tokens(text, version, case["family"].as_str())?;
    let expected = json!({
        "estimate": estimate.estimate,
        "low": estimate.low,
        "high": estimate.high,
        "estimator": estimate.estimator,
        "family": estimate.family,
    });
    Ok(json!({"expected": expected}))
}
