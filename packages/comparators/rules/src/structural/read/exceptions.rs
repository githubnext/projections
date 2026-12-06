//! Reading a rule's exceptions, keyed by its body's keys.

use super::*;

impl Reader<'_> {
    pub(super) fn exceptions(&mut self, rule: &Rule, value: &Value, path: &str) -> Vec<Exception> {
        let Value::Array(entries) = value else {
            self.error(path, "Expected a list of exceptions");
            return Vec::new();
        };
        if let Body::Never {
            reach: Reach::Transitive, ..
        } = rule.body
        {
            self.error(
                path,
                "A rule with `reach: transitive` takes no exceptions: an exception for a pair would accept every path between them. Fix the violation, or split the rule into direct rules",
            );
            return Vec::new();
        }
        let field = match &rule.body {
            Body::Values { field, .. } | Body::SameValue { field, .. } => Some(field.text.clone()),
            _ => None,
        };
        let keys: &[&str] = match &rule.body {
            body if body.relational() => &["from", "to", "max", "via", "reason"],
            Body::Values { .. } => &["entity", "field", "value", "max", "reason"],
            Body::Must { .. } => &["entity", "reason"],
            Body::SameValue { .. } => &["field", "value", "reason"],
            _ => &["members", "reason"],
        };
        let mut out: Vec<Exception> = Vec::new();
        for (index, entry) in entries.iter().enumerate() {
            let at = format!("{path}/{index}");
            let Some(fields) = self.mapping(entry, keys, &at).cloned() else {
                continue;
            };
            let reason = match fields.get("reason") {
                Some(Value::String(text)) if !text.trim().is_empty() => Some(text.clone()),
                _ => {
                    self.error(
                        &format!("{at}/reason"),
                        "Write the `reason` this violation is acceptable, in a sentence a reviewer can judge",
                    );
                    None
                }
            };
            let max = match fields.get("max") {
                None => None,
                Some(value) => match value.as_u64() {
                    Some(count) if count > 0 => Some(count as usize),
                    _ => {
                        self.error(&format!("{at}/max"), "Expected a positive whole number");
                        None
                    }
                },
            };
            if let Some(given) = fields.get("field") {
                if Some(given.as_str().unwrap_or_default()) != field.as_deref() {
                    self.error(
                        &format!("{at}/field"),
                        &format!("Expected the rule's field path, `{}`", field.clone().unwrap_or_default()),
                    );
                }
            } else if field.is_some() {
                self.error(&at, "Missing `field`, the rule's field path");
            }
            let id = |reader: &mut Self, key: &str| -> Option<String> {
                reader.text(fields.get(key), &format!("{at}/{key}"), &format!("`{key}`"))
            };
            let keys = match &rule.body {
                body if body.relational() => {
                    let from = id(self, "from");
                    let to = match fields.get("to") {
                        Some(_) => id(self, "to"),
                        None => None,
                    };
                    if to.is_some() && max.is_some() {
                        self.error(&at, "An entry gives `to` (one violation) or `max` (a budget), not both");
                    }
                    if to.is_none() && max.is_none() && !matches!(rule.body, Body::Only { .. }) {
                        self.error(&at, "Name the violation's `to`, or give a budget with `max`");
                    }
                    from.map(|from| Keys::Ends { from, to })
                }
                Body::Values { .. } => {
                    let entity = id(self, "entity");
                    let value = fields.get("value").cloned();
                    match (&value, max) {
                        (Some(_), Some(_)) => self.error(&at, "An entry gives `value` (one violation) or `max` (a budget), not both"),
                        (None, None) => self.error(&at, "Name the offending `value`, or give a budget with `max`"),
                        _ => {}
                    }
                    entity.map(|entity| Keys::Entity { entity, value })
                }
                Body::Must { .. } => id(self, "entity").map(|entity| Keys::Entity { entity, value: None }),
                Body::SameValue { .. } => match fields.get("value") {
                    Some(Value::Array(values)) if !values.is_empty() => Some(Keys::Values(sorted(values.clone()))),
                    _ => {
                        self.error(&format!("{at}/value"), "Expected the sorted list of distinct values the rule found");
                        None
                    }
                },
                _ => match fields.get("members") {
                    Some(Value::Array(members)) if !members.is_empty() && members.iter().all(Value::is_string) => {
                        let mut ids: Vec<String> = members.iter().filter_map(Value::as_str).map(str::to_owned).collect();
                        ids.sort_by(|a, b| projections_engine::utf16_cmp(a, b));
                        Some(Keys::Members(ids))
                    }
                    _ => {
                        self.error(&format!("{at}/members"), "Expected the sorted IDs of the component's members");
                        None
                    }
                },
            };
            let via = fields.get("via").and_then(|via| self.relationship_ref(via, &format!("{at}/via")));
            let (Some(keys), Some(reason)) = (keys, reason) else { continue };
            let exception = Exception {
                keys,
                via,
                max,
                reason,
                pointer: at.clone(),
            };
            if let Some(clash) = out.iter().find(|other| clashes(other, &exception)) {
                self.error(
                    &at,
                    &format!(
                        "This entry and {} both cover the same violations; for one rule and {}, entries are either exact or a single budget",
                        clash.pointer,
                        if rule.body.relational() { "`from`" } else { "entity" }
                    ),
                );
                continue;
            }
            out.push(exception);
        }
        out
    }
}

fn subject(keys: &Keys) -> Option<&str> {
    match keys {
        Keys::Ends { from, .. } => Some(from),
        Keys::Entity { entity, .. } => Some(entity),
        _ => None,
    }
}

/// Whether two entries of one rule could cover one violation: the same keys,
/// or a budget beside any entry on its `from` or entity.
fn clashes(a: &Exception, b: &Exception) -> bool {
    if a.max.is_some() || b.max.is_some() {
        return subject(&a.keys).is_some() && subject(&a.keys) == subject(&b.keys);
    }
    a.keys == b.keys
}
