//! Reading a rule tests file: strict, with every case's rules and expectations checked against the rules file.

use super::FORMAT;
use crate::rules::Source;
use crate::structural::evaluate::Completeness;
use crate::structural::model::RulesFile;
use crate::yaml::Document;
use projections_engine::{Diagnostic, Failure, pointer};
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) struct Case {
    pub(super) name: String,
    pub(super) rules: Option<Vec<String>>,
    pub(super) extraction: Value,
    pub(super) completeness: Completeness,
    pub(super) expect: BTreeMap<String, Value>,
    pub(super) path: String,
}

/// Reads a rule tests file. Without its rules file (`file`), everything is checked but the rules the cases name.
pub(super) fn read(document: &Document, file: Option<&RulesFile>) -> Result<Vec<Case>, Failure> {
    let source = Source { document };
    let mut errors: Vec<Diagnostic> = Vec::new();
    let mut error = |path: &str, message: &str| errors.extend(source.invalid(path, message));
    let value = &document.value;
    let Some(fields) = value.as_object() else {
        return Err(source.invalid("", "Expected a mapping"));
    };
    for key in fields.keys() {
        if !["$schema", "format", "version", "cases"].contains(&key.as_str()) {
            error(
                &pointer("", key),
                &format!("Unknown field `{key}`; expected $schema, format, version or cases"),
            );
        }
    }
    if fields.get("format").and_then(Value::as_str) != Some(FORMAT) {
        error("/format", &format!("Expected format `{FORMAT}`"));
    }
    if fields.get("version").and_then(Value::as_f64) != Some(0.0) {
        error("/version", "Expected version 0");
    }
    let known = |id: &str| file.is_none_or(|file| file.rules.iter().any(|rule| rule.id == id));
    let mut cases = Vec::new();
    let Some(Value::Array(entries)) = fields.get("cases") else {
        error("/cases", "Expected a list of cases");
        return Err(errors);
    };
    for (index, entry) in entries.iter().enumerate() {
        let path = format!("/cases/{index}");
        let Some(case) = entry.as_object() else {
            error(&path, "Expected a mapping");
            continue;
        };
        for key in case.keys() {
            if !["name", "rules", "extraction", "completeness", "expect"].contains(&key.as_str()) {
                error(
                    &pointer(&path, key),
                    &format!("Unknown field `{key}`; expected name, rules, extraction, completeness or expect"),
                );
            }
        }
        let name = match case.get("name").and_then(Value::as_str) {
            Some(name) if !name.trim().is_empty() => name.to_owned(),
            _ => {
                error(&format!("{path}/name"), "Every case has a name");
                String::new()
            }
        };
        let rules = match case.get("rules") {
            None => None,
            Some(Value::Array(ids)) => {
                let mut out = Vec::new();
                for (position, id) in ids.iter().enumerate() {
                    match id.as_str() {
                        Some(id) if known(id) => out.push(id.to_owned()),
                        Some(id) => error(&format!("{path}/rules/{position}"), &format!("The rules file has no rule `{id}`")),
                        None => error(&format!("{path}/rules/{position}"), "Expected a rule's id"),
                    }
                }
                Some(out)
            }
            Some(_) => {
                error(&format!("{path}/rules"), "Expected a list of rule ids");
                None
            }
        };
        let completeness = match case.get("completeness") {
            None => Completeness::default(),
            Some(value) => Completeness::parse(value).unwrap_or_else(|message| {
                error(&format!("{path}/completeness"), &message);
                Completeness::default()
            }),
        };
        let mut expect = BTreeMap::new();
        match case.get("expect") {
            Some(Value::Object(results)) => {
                for (id, expected) in results {
                    let at = pointer(&format!("{path}/expect"), id);
                    if !known(id) {
                        error(&at, &format!("The rules file has no rule `{id}`"));
                        continue;
                    }
                    let Some(fields) = expected.as_object() else {
                        error(&at, "Expected a mapping of outcome, selected and violations");
                        continue;
                    };
                    for key in fields.keys() {
                        if !["outcome", "selected", "violations"].contains(&key.as_str()) {
                            error(
                                &pointer(&at, key),
                                &format!("Unknown field `{key}`; expected outcome, selected or violations"),
                            );
                        }
                    }
                    match fields.get("outcome").and_then(Value::as_str) {
                        Some("pass" | "violation" | "inconclusive" | "error") => {}
                        _ => error(&format!("{at}/outcome"), "Expected pass, violation, inconclusive or error"),
                    }
                    match fields.get("violations") {
                        None if fields.get("outcome").and_then(Value::as_str) == Some("violation") => {
                            error(&at, "List every violation the rule reports, by its keys");
                        }
                        Some(Value::Array(listed)) if listed.iter().all(Value::is_object) => {}
                        Some(_) => error(
                            &format!("{at}/violations"),
                            "Expected a list of violations, each a mapping of its keys",
                        ),
                        None => {}
                    }
                    expect.insert(id.clone(), expected.clone());
                }
            }
            _ => error(&format!("{path}/expect"), "Expected a mapping of rule ids to results"),
        }
        for id in rules.clone().unwrap_or_else(|| {
            file.map(|file| file.rules.iter().map(|rule| rule.id.clone()).collect())
                .unwrap_or_default()
        }) {
            if !expect.contains_key(&id) {
                error(&format!("{path}/expect"), &format!("Give rule `{id}`'s expected outcome"));
            }
        }
        for id in expect.keys() {
            if rules.as_ref().is_some_and(|rules| !rules.contains(id)) {
                error(&format!("{path}/expect"), &format!("Rule `{id}` is not among the case's rules"));
            }
        }
        cases.push(Case {
            name,
            rules,
            extraction: case.get("extraction").cloned().unwrap_or(Value::Null),
            completeness,
            expect,
            path,
        });
    }
    if errors.is_empty() { Ok(cases) } else { Err(errors) }
}
