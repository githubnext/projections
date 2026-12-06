//! What an extraction declares complete, and what a rule reads: a rule's
//! coverage is complete when the extraction declares complete everything it reads.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Complete,
    Partial,
    Unknown,
}

impl Status {
    fn parse(text: &str) -> Option<Status> {
        match text {
            "complete" => Some(Status::Complete),
            "partial" => Some(Status::Partial),
            "unknown" => Some(Status::Unknown),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Status::Complete => "complete",
            Status::Partial => "partial",
            Status::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Debug)]
struct KindCompleteness {
    status: Status,
    fields: BTreeMap<String, Status>,
}

/// What an extraction declares complete, per entity and relationship kind and
/// per `data` field of a kind. Kinds and fields it doesn't name are complete.
#[derive(Clone, Debug, Default)]
pub struct Completeness {
    pub declared: bool,
    collections: [BTreeMap<String, KindCompleteness>; 2],
}

impl Completeness {
    /// Reads `{entities?: {kind: status | {status, fields?: {field: status}}}, relationships?: …}`.
    pub fn parse(value: &Value) -> Result<Completeness, String> {
        let Some(fields) = value.as_object() else {
            return Err("Expected a mapping of `entities` and `relationships`".into());
        };
        let mut completeness = Completeness {
            declared: true,
            ..Default::default()
        };
        for (key, kinds) in fields {
            let index = match key.as_str() {
                "entities" => 0,
                "relationships" => 1,
                _ => return Err(format!("Unknown field `{key}`; expected entities or relationships")),
            };
            let Some(kinds) = kinds.as_object() else {
                return Err(format!("`{key}` is a mapping of kinds"));
            };
            for (kind, declared) in kinds {
                let status_of = |value: &Value| {
                    value
                        .as_str()
                        .and_then(Status::parse)
                        .ok_or_else(|| format!("`{kind}`: expected complete, partial or unknown"))
                };
                let entry = match declared {
                    Value::String(_) => KindCompleteness {
                        status: status_of(declared)?,
                        fields: BTreeMap::new(),
                    },
                    Value::Object(object) => {
                        if let Some(key) = object.keys().find(|key| *key != "status" && *key != "fields") {
                            return Err(format!("`{kind}`: unknown field `{key}`; expected status or fields"));
                        }
                        let declared_fields = match object.get("fields") {
                            None => None,
                            Some(Value::Object(fields)) => Some(fields),
                            Some(_) => return Err(format!("`{kind}`: `fields` is a mapping of `data.<field>` to a status")),
                        };
                        let mut fields = BTreeMap::new();
                        for (field, status) in declared_fields.into_iter().flatten() {
                            if !field.starts_with("data.") {
                                return Err(format!("`{kind}`: completeness is declared for `data.<field>`, not `{field}`"));
                            }
                            fields.insert(field.clone(), status_of(status)?);
                        }
                        KindCompleteness {
                            status: object.get("status").map(status_of).transpose()?.unwrap_or(Status::Complete),
                            fields,
                        }
                    }
                    _ => return Err(format!("`{kind}`: expected a status or {{status, fields}}")),
                };
                completeness.collections[index].insert(kind.clone(), entry);
            }
        }
        Ok(completeness)
    }

    /// What a rule reads that is not declared complete.
    pub(super) fn gaps(&self, reads: &Reads) -> Vec<String> {
        let mut gaps = Vec::new();
        for (index, (collection, noun)) in [(&reads.entities, "entity"), (&reads.relationships, "relationship")]
            .into_iter()
            .enumerate()
        {
            if !collection.used {
                continue;
            }
            let declared = &self.collections[index];
            let kinds: Vec<&String> = match &collection.kinds {
                Some(kinds) => kinds.iter().collect(),
                None => declared.keys().collect(),
            };
            for kind in kinds {
                let Some(entry) = declared.get(kind) else { continue };
                if entry.status != Status::Complete {
                    gaps.push(format!("{noun} kind `{kind}` is {}", entry.status.name()));
                    continue;
                }
                for (field, status) in &entry.fields {
                    if *status != Status::Complete && (collection.any_field || collection.fields.contains(field)) {
                        gaps.push(format!("`{field}` of {noun} kind `{kind}` is {}", status.name()));
                    }
                }
            }
        }
        gaps
    }
}

#[derive(Clone, Debug, Default)]
pub(super) struct CollectionReads {
    pub(super) used: bool,
    /// The kinds read, or `None` for every kind.
    pub(super) kinds: Option<BTreeSet<String>>,
    pub(super) fields: BTreeSet<String>,
    /// A CEL expression reads the item, so any field may matter.
    pub(super) any_field: bool,
}

impl CollectionReads {
    pub(super) fn kinds(&mut self, kinds: Option<&Vec<String>>) {
        let first = !self.used;
        self.used = true;
        match (kinds, first) {
            (Some(kinds), true) => self.kinds = Some(kinds.iter().cloned().collect()),
            (Some(kinds), false) => {
                if let Some(known) = &mut self.kinds {
                    known.extend(kinds.iter().cloned());
                }
            }
            (None, _) => self.kinds = None,
        }
    }
}

/// What a rule reads: the kinds its selections match and the fields its
/// selectors, bodies and lookups read.
#[derive(Clone, Debug, Default)]
pub(super) struct Reads {
    pub(super) entities: CollectionReads,
    pub(super) relationships: CollectionReads,
}
