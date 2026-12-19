//! Tools that read projections: listing them, comparing revisions and
//! exploring candidates over history.

mod compare;
mod explore;
mod steps;
mod sweep;

use std::fmt::Write as _;

use serde_json::{Value, json};

use super::{Answer, Failure, OnDrop, Outcome, POLL, TRUST_HINT, encode, get, plural, post, text};
use crate::service::Service;

pub(super) use compare::compare;
#[cfg(test)]
pub(super) use compare::summarize_comparison;
pub(super) use explore::explore;
#[cfg(test)]
pub(super) use sweep::summarize_sweep;
pub(super) use sweep::sweep;

/// How many of the built-in projections that apply but aren't adopted `list_projections` names; it counts the rest.
const BUILT_INS_NAMED: usize = 20;

/// A definition's part in words.
pub(crate) fn part_text(name: &str, value: &Value) -> String {
    match (name, value) {
        ("comparator", Value::Null) => "default".to_owned(),
        ("comparator", value) if crate::artifact::definition_builtin(&json!({"comparator": value})).is_some() => {
            format!("built-in {}", value.as_str().unwrap_or_else(|| text(&value["builtin"])))
        }
        ("comparator", Value::String(file)) => format!("custom {file}"),
        ("comparator", value) if value["file"].is_string() => {
            format!("custom {}", text(&value["file"]))
        }
        ("comparator", value) => format!("default with options {}", value["options"]),
        (_, Value::String(id)) => id.clone(),
        ("extractor", value) if value["command"].is_array() => {
            let argv: Vec<&str> = value["command"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            format!("command `{}`", argv.join(" "))
        }
        ("renderer", value) if value["bundle"].is_string() => {
            format!("custom bundle {}", text(&value["bundle"]))
        }
        ("renderer", value) if value["source"].is_string() => {
            format!("custom renderer package {}", text(&value["source"]))
        }
        (_, value) => value.to_string(),
    }
}

pub(super) async fn list_projections(service: &Service, input: &Value) -> Answer {
    let reference = input["ref"].as_str().unwrap_or("working-tree");
    let body = get(service, &format!("/api/definitions?ref={}", encode(reference))).await?;
    let policies: Vec<&Value> = body["policies"].as_array().into_iter().flatten().collect();
    let mut out = String::new();
    let mut projections = Vec::new();
    let definitions: Vec<&Value> = body["definitions"].as_array().into_iter().flatten().collect();
    let explore = service.explore();
    let _ = writeln!(
        out,
        "{} at {reference}{}{}",
        plural(definitions.len(), "projection", "projections"),
        if explore {
            " (explore candidates: this repository defines no projections of its own yet; adopt the ones the person chooses)"
        } else {
            ""
        },
        if definitions.is_empty() { "." } else { ":" }
    );
    for definition in &definitions {
        let id = text(&definition["id"]);
        let policy = policies.iter().find(|policy| policy["id"] == id).copied().unwrap_or(&Value::Null);
        let title = definition["title"].as_str().unwrap_or(id);
        let (extractor, renderer, comparator) = (
            part_text("extractor", &definition["extractor"]),
            part_text("renderer", &definition["renderer"]),
            part_text("comparator", &definition["comparator"]),
        );
        let requires_trust = policy["requiresTrust"] == true;
        let renderer_trust = policy["rendererRequiresTrust"] == true;
        let _ = writeln!(
            out,
            "- {id}: {title}. Extractor {extractor}; renderer {renderer}; comparator {comparator}{}{}",
            if requires_trust {
                "; runs repository code (needs trust)"
            } else {
                ""
            },
            if renderer_trust { "; custom renderer (needs trust)" } else { "" }
        );
        projections.push(json!({"id": id, "title": title, "extractor": definition["extractor"],
            "renderer": definition["renderer"], "comparator": definition["comparator"],
            "requiresTrust": requires_trust, "rendererRequiresTrust": renderer_trust}));
    }
    let invalid: Vec<&Value> = body["invalid"].as_array().into_iter().flatten().collect();
    if !invalid.is_empty() {
        let _ = writeln!(out, "Invalid definition files ({}):", invalid.len());
        for failure in &invalid {
            let _ = writeln!(out, "- {}", crate::runtime::invalid_summary(failure));
        }
    }
    let built_ins = not_adopted(service, reference, &definitions, &invalid).await?;
    if !built_ins.is_empty() {
        let ids: Vec<&str> = built_ins
            .iter()
            .filter_map(|candidate| candidate["id"].as_str())
            .take(BUILT_INS_NAMED)
            .collect();
        let more = built_ins.len().saturating_sub(ids.len());
        let _ = writeln!(
            out,
            "Built-in projections that also apply here, not adopted: {}{}. explore describes them; adopt keeps one.",
            ids.join(", "),
            if more == 0 { String::new() } else { format!(" and {more} more") }
        );
    }
    let authorized = body["executionAuthorized"] == true;
    if !authorized && projections.iter().any(|item| item["requiresTrust"] == true) {
        let _ = writeln!(
            out,
            "Repository code doesn't run here, so projections that need trust can't extract. {TRUST_HINT}."
        );
    }
    Ok(Outcome::new(
        out,
        json!({"ref": reference, "explore": explore, "executionAuthorized": authorized,
            "projections": projections, "invalid": invalid,
            "builtIns": built_ins.iter().map(|candidate| json!({"id": candidate["id"], "title": candidate["title"],
                "extractor": candidate["extractor"], "renderer": candidate["renderer"],
                "requiresTrust": candidate["requiresTrust"]})).collect::<Vec<_>>()}),
    ))
}

/// The built-in projections that apply to the working tree now whose IDs aren't among its `definitions` or `invalid`
/// definition files. An explore session already lists them as its projections, and explore reads only the working
/// tree.
async fn not_adopted(service: &Service, reference: &str, definitions: &[&Value], invalid: &[&Value]) -> Result<Vec<Value>, Failure> {
    if service.explore() || reference != "working-tree" {
        return Ok(Vec::new());
    }
    let explored = get(service, "/api/explore").await?;
    let listed: Vec<&Value> = definitions.iter().chain(invalid).map(|item| &item["id"]).collect();
    Ok(explored["candidates"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|candidate| candidate["adopted"].is_null() && !listed.contains(&&candidate["id"]))
        .cloned()
        .collect())
}

/// Runs an extraction or comparison job to its end; cancelled with the call.
pub(super) async fn run_job(service: &Service, body: &Value) -> Result<Value, Failure> {
    let created = post(service, "/api/jobs", body).await?;
    let id = text(&created["id"]).to_owned();
    let mut cancel = OnDrop(Some(|| service.cancel_job(&id)));
    loop {
        let job = get(service, &format!("/api/jobs/{id}")).await?;
        match text(&job["status"]) {
            "running" => tokio::time::sleep(POLL).await,
            "completed" => {
                cancel.disarm();
                return Ok(job);
            }
            status => {
                cancel.disarm();
                let diagnostic = &job["diagnostics"][0];
                let mut message = diagnostic["message"]
                    .as_str()
                    .unwrap_or(if status == "cancelled" {
                        "The job was cancelled"
                    } else {
                        "The job failed"
                    })
                    .to_owned();
                if diagnostic["code"] == "TRUST_REQUIRED" {
                    let _ = write!(message, ". {TRUST_HINT}.");
                }
                return Err(Failure(message));
            }
        }
    }
}
