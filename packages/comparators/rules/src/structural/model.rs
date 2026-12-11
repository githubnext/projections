//! A structural rules file, read: its selectors, tables and rules, each with
//! its exceptions.

use super::glob::Glob;
use crate::rules::Location;
use cel::Program;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A field of an item, written from the item: `id`, `kind` or `data.` and the
/// field's name, with one `.name` step per nested object.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FieldPath {
    pub text: String,
    /// The steps under `data`, or empty for `id` and `kind`.
    steps: Vec<String>,
}

impl FieldPath {
    pub fn parse(text: &str) -> Result<FieldPath, String> {
        if text == "id" || text == "kind" {
            return Ok(FieldPath {
                text: text.to_owned(),
                steps: Vec::new(),
            });
        }
        let steps: Vec<String> = match text.strip_prefix("data.") {
            Some(rest) => rest.split('.').map(str::to_owned).collect(),
            None => return Err(format!("`{text}` is no field path: write `id`, `kind` or `data.<field>`")),
        };
        if steps.iter().any(String::is_empty) {
            return Err(format!("`{text}` has an empty step"));
        }
        Ok(FieldPath {
            text: text.to_owned(),
            steps,
        })
    }

    /// The field of `data` the path starts with, which completeness is
    /// declared for; `None` for `id` and `kind`.
    pub fn data_field(&self) -> Option<String> {
        self.steps.first().map(|first| format!("data.{first}"))
    }

    /// The value at the path, or `None` when a step is absent.
    pub fn get<'a>(&self, item: &'a Value) -> Option<&'a Value> {
        if self.steps.is_empty() {
            return item.get(&self.text);
        }
        let mut value = item.get("data")?;
        for step in &self.steps {
            value = value.as_object()?.get(step)?;
        }
        Some(value)
    }
}

/// A CEL expression, compiled when the file loads.
pub struct Expression {
    pub source: String,
    pub location: Location,
    pub program: Arc<Program>,
    /// Whether it reads entities beyond its item: `entity(id)`, a
    /// relationship's `from` and `to`, or a `never` violation's `path`.
    pub reads_entities: bool,
}

impl std::fmt::Debug for Expression {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.source)
    }
}

/// A declared selector by name, or one written in place.
#[derive(Debug)]
pub enum Ref<T> {
    Named(String),
    Inline(Box<T>),
}

/// How a selector matches a `data` field.
#[derive(Debug)]
pub enum DataMatch {
    Glob(Glob),
    Exact(Value),
}

/// Matches entities.
#[derive(Debug, Default)]
pub struct EntitySelector {
    pub kind: Option<Vec<String>>,
    pub name: Option<Vec<Glob>>,
    pub path: Option<Vec<Glob>>,
    pub id: Option<Vec<Glob>>,
    pub data: Vec<(String, DataMatch)>,
    pub within: Option<String>,
    pub not: Option<Ref<EntitySelector>>,
    pub predicate: Option<Expression>,
}

/// Matches relationships by themselves.
#[derive(Debug, Default)]
pub struct RelationshipSelector {
    pub kind: Option<Vec<String>>,
    pub data: Vec<(String, DataMatch)>,
    pub within: Option<String>,
    pub not: Option<Ref<RelationshipSelector>>,
    pub predicate: Option<Expression>,
}

/// Chooses relationships by their ends and themselves; an absent part
/// matches anything.
#[derive(Debug, Default)]
pub struct Selection {
    pub from: Option<Ref<EntitySelector>>,
    pub to: Option<Ref<EntitySelector>>,
    pub via: Option<Ref<RelationshipSelector>>,
}

#[derive(Debug)]
pub struct Named<T> {
    pub name: String,
    pub description: String,
    pub selector: T,
}

#[derive(Debug)]
pub struct Row {
    pub key: Glob,
    pub columns: BTreeMap<String, Vec<Glob>>,
}

#[derive(Debug)]
pub struct Table {
    pub name: String,
    pub key: FieldPath,
    pub columns: Vec<String>,
    pub rows: Vec<Row>,
}

impl Table {
    /// The row for a key value: the first that matches (rows that overlap
    /// were rejected unless the table takes the first).
    pub fn row(&self, value: &str) -> Option<&Row> {
        self.rows.iter().find(|row| row.key.matches(value))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    Violation,
    Skip,
}

#[derive(Debug)]
pub struct Lookup {
    pub table: String,
    pub columns: Vec<String>,
    pub missing: Missing,
}

#[derive(Debug)]
pub enum Target {
    Entities(Ref<EntitySelector>),
    Lookup(Lookup),
}

#[derive(Debug)]
pub struct Allow {
    pub to: Option<Target>,
    pub via: Option<Ref<RelationshipSelector>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Direct,
    Transitive,
}

#[derive(Debug)]
pub enum ValuesMode {
    NoneOf(Vec<Value>),
    SubsetOf(Vec<Value>),
}

#[derive(Debug)]
pub enum MustSelect {
    Entities(Ref<EntitySelector>),
    Relationships(Selection),
}

#[derive(Debug)]
pub enum Body {
    Never {
        select: Selection,
        reach: Reach,
    },
    Only {
        scope: Selection,
        allow: Vec<Allow>,
    },
    Values {
        select: Ref<EntitySelector>,
        field: FieldPath,
        mode: ValuesMode,
    },
    Must {
        select: MustSelect,
        expression: Expression,
    },
    NoCycles {
        select: Selection,
    },
    SameValue {
        select: Ref<EntitySelector>,
        field: FieldPath,
    },
}

impl Body {
    pub fn name(&self) -> &'static str {
        match self {
            Body::Never { .. } => "never",
            Body::Only { .. } => "only",
            Body::Values { .. } => "values",
            Body::Must { .. } => "must",
            Body::NoCycles { .. } => "no-cycles",
            Body::SameValue { .. } => "same-value",
        }
    }

    /// Whether the body's violations are keyed by their ends.
    pub fn relational(&self) -> bool {
        match self {
            Body::Never { .. } | Body::Only { .. } => true,
            Body::Must { select, .. } => matches!(select, MustSelect::Relationships(_)),
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Required,
    Advisory,
}

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Level::Required => "required",
            Level::Advisory => "advisory",
        }
    }
}

/// What an exception names, by the keys of its rule's body.
#[derive(Debug, Clone, PartialEq)]
pub enum Keys {
    /// `from` and `to`; `to` is absent for a missing row and for a budget.
    Ends { from: String, to: Option<String> },
    /// `entity`, with `field` and `value` for a `values` rule (`value` is
    /// absent for a budget).
    Entity { entity: String, value: Option<Value> },
    /// `field` and the sorted distinct `value`s of a `same-value` rule.
    Values(Vec<Value>),
    /// The sorted IDs of a `no-cycles` component.
    Members(Vec<String>),
}

#[derive(Debug)]
pub struct Exception {
    pub keys: Keys,
    pub via: Option<Ref<RelationshipSelector>>,
    /// A budget: how many violations on the entry's `from` or `entity` it accepts.
    pub max: Option<usize>,
    pub reason: String,
    pub pointer: String,
}

#[derive(Debug)]
pub struct Rule {
    pub id: String,
    pub description: String,
    pub level: Level,
    pub body: Body,
    pub message: Option<Expression>,
    pub exceptions: Vec<Exception>,
    pub pointer: String,
}

/// The extractor and identity version a file's exceptions were recorded
/// against (`recorded-with`): IDs mean the same thing only within one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recorded {
    pub extractor: String,
    pub version: String,
}

/// The token estimator a file's `tokens()` calls estimate with (`tokens`): a version, which never changes, and
/// optionally one of its families.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TokenSettings {
    pub estimator: String,
    pub family: Option<String>,
}

/// A structural rules file, read and checked.
#[derive(Debug, Default)]
pub struct RulesFile {
    pub recorded_with: Option<Recorded>,
    pub tokens: Option<TokenSettings>,
    pub entity_selectors: Vec<Named<EntitySelector>>,
    pub relationship_selectors: Vec<Named<RelationshipSelector>>,
    pub tables: Vec<Table>,
    pub rules: Vec<Rule>,
    /// The file's canonical form (RFC 8785 JSON of its parsed value).
    pub canonical: String,
}

impl RulesFile {
    pub fn entity_selector(&self, name: &str) -> Option<&EntitySelector> {
        self.entity_selectors
            .iter()
            .find(|named| named.name == name)
            .map(|named| &named.selector)
    }

    pub fn relationship_selector(&self, name: &str) -> Option<&RelationshipSelector> {
        self.relationship_selectors
            .iter()
            .find(|named| named.name == name)
            .map(|named| &named.selector)
    }

    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables.iter().find(|table| table.name == name)
    }
}
