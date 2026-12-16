//! Reading a structural rules file: strict, so every key is known and every
//! reference to a selector, table or column resolves, and every problem names
//! its line and column.

mod bodies;
mod exceptions;
mod fields;
mod selectors;
mod tables;

use super::cel::{NO_ESTIMATOR, check, environment};
use super::glob::Glob;
use super::model::*;
use crate::rules::Source;
use crate::yaml::Document;
use cel::Env;
use projections_engine::{Diagnostic, Failure, pointer};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub const FORMAT: &str = "projections.rules";

const ENTITY_KEYS: [&str; 8] = ["kind", "name", "path", "id", "data", "in", "not", "where"];
const RELATIONSHIP_KEYS: [&str; 5] = ["kind", "data", "in", "not", "where"];
const SELECTION_KEYS: [&str; 3] = ["from", "to", "via"];
pub const BODIES: [&str; 6] = ["never", "only", "values", "must", "no-cycles", "same-value"];

/// What a CEL expression in each place can see.
const ITEM: &[&str] = &["item"];
const RELATIONSHIP: &[&str] = &["item", "from", "to"];

struct Reader<'a> {
    source: Source<'a>,
    env: Arc<Env>,
    errors: Vec<Diagnostic>,
    entity_names: BTreeSet<String>,
    relationship_names: BTreeSet<String>,
    tables: Vec<Table>,
    /// Whether the file names a token estimator, which `tokens()` needs.
    tokens: bool,
    /// Every CEL expression read, where it is and what it can see, for editors.
    #[cfg(feature = "editing")]
    sites: Vec<Site>,
}

#[cfg(feature = "editing")]
/// One CEL expression of a rules file, for an editor: its JSON pointer, its text and the variables it can see.
#[derive(Debug, Clone)]
pub struct Site {
    pub path: String,
    pub source: String,
    pub variables: Vec<&'static str>,
}

#[cfg(feature = "editing")]
/// A rules file's expressions, for an editor, read however much of the file is wrong: each expression, the file's
/// table names (`tables.<name>.row`) and whether it names a token estimator (`tokens()`).
#[derive(Debug, Clone, Default)]
pub struct Sites {
    pub sites: Vec<Site>,
    pub tables: Vec<String>,
    pub tokens: bool,
}

/// A number that is a positive whole number, however YAML wrote it (`1`, `1.0`, `1e0`).
fn whole(number: &serde_json::Number) -> Option<u64> {
    let float = number.as_f64()?;
    (float >= 1.0 && float.fract() == 0.0).then_some(float as u64)
}

fn reader(document: &Document) -> Reader<'_> {
    Reader {
        source: Source { document },
        env: environment(),
        errors: Vec::new(),
        entity_names: BTreeSet::new(),
        relationship_names: BTreeSet::new(),
        tables: Vec::new(),
        tokens: false,
        #[cfg(feature = "editing")]
        sites: Vec::new(),
    }
}

/// Reads and checks a rules file.
pub fn read(document: &Document) -> Result<RulesFile, Failure> {
    let mut reader = reader(document);
    let file = reader.file(&document.value);
    if reader.errors.is_empty() { Ok(file) } else { Err(reader.errors) }
}

/// Reads a rules file for an editor: its expressions, whatever else is wrong with it.
#[cfg(feature = "editing")]
pub fn sites(document: &Document) -> Sites {
    let mut reader = reader(document);
    let file = reader.file(&document.value);
    Sites {
        sites: reader.sites,
        tables: file.tables.iter().map(|table| table.name.clone()).collect(),
        tokens: reader.tokens,
    }
}

impl Reader<'_> {
    fn file(&mut self, value: &Value) -> RulesFile {
        let mut file = RulesFile::default();
        let Some(fields) = self.mapping(
            value,
            &[
                "$schema",
                "format",
                "version",
                "recorded-with",
                "tokens",
                "selectors",
                "tables",
                "rules",
            ],
            "",
        ) else {
            return file;
        };
        if fields.get("format").and_then(Value::as_str) != Some(FORMAT) {
            self.error("/format", &format!("Expected format `{FORMAT}`"));
        }
        if fields.get("version").and_then(Value::as_f64) != Some(0.0) {
            self.error("/version", "Expected version 0");
        }
        if let Some(recorded) = fields.get("recorded-with") {
            file.recorded_with = self.recorded(recorded);
        }
        if let Some(tokens) = fields.get("tokens") {
            file.tokens = self.token_settings(tokens);
            self.tokens = true;
        }
        let selectors = fields.get("selectors");
        if let Some(selectors) = selectors
            && let Some(groups) = self.mapping(selectors, &["entities", "relationships"], "/selectors")
        {
            for (group, names) in [
                ("entities", &mut self.entity_names),
                ("relationships", &mut self.relationship_names),
            ] {
                if let Some(Value::Object(entries)) = groups.get(group) {
                    names.extend(entries.keys().cloned());
                }
            }
        }
        for name in self
            .entity_names
            .intersection(&self.relationship_names)
            .cloned()
            .collect::<Vec<_>>()
        {
            self.error(
                &pointer("/selectors/relationships", &name),
                &format!("`{name}` names an entity selector too; selector names are unique across both"),
            );
        }
        if let Some(tables) = fields.get("tables") {
            match tables.as_object() {
                Some(entries) => {
                    for (name, table) in entries {
                        if let Some(table) = self.table(name, table, &pointer("/tables", name)) {
                            self.tables.push(table);
                        }
                    }
                }
                None => self.error("/tables", "Expected a mapping of tables"),
            }
        }
        if let Some(selectors) = selectors.and_then(Value::as_object) {
            if let Some(entities) = selectors.get("entities") {
                match entities.as_object() {
                    Some(entries) => {
                        for (name, selector) in entries {
                            let path = pointer("/selectors/entities", name);
                            if let Some((description, selector)) = self.named(selector, &path, |reader, value, path| {
                                reader.entity_selector(value, path, &ENTITY_KEYS)
                            }) {
                                file.entity_selectors.push(Named {
                                    name: name.clone(),
                                    description,
                                    selector,
                                });
                            }
                        }
                    }
                    None => self.error("/selectors/entities", "Expected a mapping of selectors"),
                }
            }
            if let Some(relationships) = selectors.get("relationships") {
                match relationships.as_object() {
                    Some(entries) => {
                        for (name, selector) in entries {
                            let path = pointer("/selectors/relationships", name);
                            if let Some((description, selector)) = self.named(selector, &path, |reader, value, path| {
                                reader.relationship_selector(value, path, &RELATIONSHIP_KEYS)
                            }) {
                                file.relationship_selectors.push(Named {
                                    name: name.clone(),
                                    description,
                                    selector,
                                });
                            }
                        }
                    }
                    None => self.error("/selectors/relationships", "Expected a mapping of selectors"),
                }
            }
        }
        self.cycles(&file);
        match fields.get("rules") {
            Some(Value::Array(rules)) => {
                let mut ids = BTreeSet::new();
                for (index, rule) in rules.iter().enumerate() {
                    let path = format!("/rules/{index}");
                    if let Some(rule) = self.rule(rule, &path) {
                        if !ids.insert(rule.id.clone()) {
                            self.error(&format!("{path}/id"), &format!("Rule `{}` is defined twice", rule.id));
                        }
                        file.rules.push(rule);
                    }
                }
            }
            Some(_) => self.error("/rules", "Expected a list of rules"),
            None => self.error("", "Missing rules"),
        }
        file.tables = std::mem::take(&mut self.tables);
        match projections_engine::canonical(value) {
            Ok(canonical) => file.canonical = canonical,
            Err(failure) => self.errors.extend(failure),
        }
        file
    }

    /// `tokens`: the token estimator version `tokens()` estimates with, one this interpreter ships, and optionally one
    /// of its families. A version it doesn't ship is newer than it.
    fn token_settings(&mut self, value: &Value) -> Option<TokenSettings> {
        let fields = self.mapping(value, &["estimator", "family"], "/tokens")?.clone();
        // YAML reads `estimator: 1` (or `1.0`) as a number; a version is its whole number's digits either way.
        let estimator = match fields.get("estimator") {
            Some(Value::Number(number)) => match whole(number) {
                Some(version) => version.to_string(),
                None => {
                    self.error("/tokens/estimator", "Expected a token estimator version, a whole number such as 1");
                    return None;
                }
            },
            other => self.text(other, "/tokens/estimator", "a token estimator version")?,
        };
        let Ok(weights) = projections_tokens::estimator(&estimator) else {
            let known: Vec<&str> = projections_tokens::versions().collect();
            let message = format!(
                "Token estimator `{estimator}` is newer than this Projections, which has {}; upgrade it",
                known.join(", ")
            );
            self.error("/tokens/estimator", &message);
            return None;
        };
        let family = match fields.get("family") {
            Some(family) => {
                let family = self.text(Some(family), "/tokens/family", "a tokenizer family")?;
                if let Err(error) = weights.family(Some(&family)) {
                    self.error("/tokens/family", &error.to_string());
                    return None;
                }
                Some(family)
            }
            None => None,
        };
        Some(TokenSettings { estimator, family })
    }

    /// `recorded-with`: the extractor and identity version the exceptions were recorded against.
    fn recorded(&mut self, value: &Value) -> Option<Recorded> {
        let fields = self.mapping(value, &["extractor", "version"], "/recorded-with")?.clone();
        let extractor = self.text(fields.get("extractor"), "/recorded-with/extractor", "the extractor's ID");
        let version = match fields.get("version") {
            Some(Value::Number(number)) => Some(number.to_string()),
            other => self.text(other, "/recorded-with/version", "the extractor's identity version"),
        };
        Some(Recorded {
            extractor: extractor?,
            version: version?,
        })
    }

    fn named<T>(&mut self, value: &Value, path: &str, read: impl FnOnce(&mut Self, &Value, &str) -> Option<T>) -> Option<(String, T)> {
        let mut fields = value.as_object().cloned().unwrap_or_default();
        let description = fields.remove("description");
        let description = self.text(description.as_ref(), &format!("{path}/description"), "a description");
        let selector = read(self, &Value::Object(fields), path)?;
        Some((description.unwrap_or_default(), selector))
    }

    fn rule(&mut self, value: &Value, path: &str) -> Option<Rule> {
        let mut allowed = vec!["id", "description", "enforcement", "exceptions"];
        allowed.extend(BODIES);
        let fields = self.mapping(value, &allowed, path)?.clone();
        let id = self.text(fields.get("id"), &format!("{path}/id"), "an id");
        if let Some(id) = &id
            && !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            self.error(&format!("{path}/id"), "A rule's id is lowercase letters, digits and hyphens");
        }
        self.text(fields.get("description"), &format!("{path}/description"), "a description");
        let level = match fields.get("enforcement").and_then(Value::as_str) {
            Some("required") => Some(Level::Required),
            Some("advisory") => Some(Level::Advisory),
            _ => {
                self.error(
                    &format!("{path}/enforcement"),
                    "Expected the rule's enforcement level: `required` or `advisory`",
                );
                None
            }
        };
        let bodies: Vec<&str> = BODIES.iter().copied().filter(|body| fields.contains_key(*body)).collect();
        if bodies.len() != 1 {
            self.error(path, &format!("A rule has exactly one body: one of {}", BODIES.join(", ")));
            return None;
        }
        let name = bodies[0];
        let (body, message) = self.body(name, &fields[name], &pointer(path, name))?;
        let mut rule = Rule {
            id: id?,
            description: fields.get("description").and_then(Value::as_str).unwrap_or_default().to_owned(),
            level: level?,
            body,
            message,
            exceptions: Vec::new(),
            pointer: path.to_owned(),
        };
        if let Some(exceptions) = fields.get("exceptions") {
            rule.exceptions = self.exceptions(&rule, exceptions, &format!("{path}/exceptions"));
        }
        Some(rule)
    }
}

/// Values sorted by their canonical JSON, the order violations list them in.
pub fn sorted(mut values: Vec<Value>) -> Vec<Value> {
    values.sort_by_key(|value| projections_engine::canonical(value).unwrap_or_default());
    values.dedup();
    values
}

fn list(names: &BTreeSet<String>) -> String {
    if names.is_empty() {
        "none".into()
    } else {
        names.iter().map(|name| format!("`{name}`")).collect::<Vec<_>>().join(", ")
    }
}
