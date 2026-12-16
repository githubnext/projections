//! Reading a rule's body.

use super::*;

impl Reader<'_> {
    pub(super) fn body(&mut self, name: &str, value: &Value, path: &str) -> Option<(Body, Option<Expression>)> {
        let keys: &[&str] = match name {
            "never" => &["select", "reach", "message"],
            "only" => &["scope", "allow", "message"],
            "values" => &["select", "field", "none-of", "subset-of", "message"],
            "must" => &["select", "expression", "message"],
            "no-cycles" => &["select", "message"],
            _ => &["select", "field", "message"],
        };
        let fields = self.mapping(value, keys, path)?.clone();
        let at = |key: &str| pointer(path, key);
        let required = |reader: &mut Self, key: &str| -> Option<Value> {
            let value = fields.get(key).cloned();
            if value.is_none() {
                reader.error(path, &format!("`{name}` needs `{key}`"));
            }
            value
        };
        let relational = matches!(name, "never" | "only")
            || matches!(&fields.get("select"), Some(Value::Object(select)) if name == "must" && SELECTION_KEYS.iter().any(|key| select.contains_key(*key)));
        // A `never` rule's message also reads `path`: the entities from `from` to `to`, in order.
        let message_variables: &[&'static str] = match (name, relational) {
            ("never", _) => &["violation", "from", "to", "path"],
            (_, true) => &["violation", "from", "to"],
            (_, false) => &["violation", "item"],
        };
        let message = match (name, fields.get("message")) {
            ("must", Some(message)) => self.expression(message, &at("message"), if relational { RELATIONSHIP } else { ITEM }),
            ("must", None) => {
                self.error(path, "`must` needs a `message`: there is no fixed vocabulary to generate one from");
                None
            }
            (_, Some(message)) => self.expression(message, &at("message"), message_variables),
            (_, None) => None,
        };
        let body = match name {
            "never" => {
                let select = required(self, "select")?;
                let select = self.selection(&select, &at("select"));
                let reach = match fields.get("reach").and_then(Value::as_str) {
                    Some("direct") => Some(Reach::Direct),
                    Some("transitive") => Some(Reach::Transitive),
                    _ => {
                        self.error(&at("reach"), "Expected `reach: direct` or `reach: transitive`");
                        None
                    }
                };
                Body::Never {
                    select: select?,
                    reach: reach?,
                }
            }
            "only" => {
                let scope = required(self, "scope")?;
                let scope = self.selection(&scope, &at("scope"));
                let mut allow = Vec::new();
                match required(self, "allow")? {
                    Value::Array(entries) if !entries.is_empty() => {
                        for (index, entry) in entries.iter().enumerate() {
                            let entry_path = format!("{}/{index}", at("allow"));
                            let Some(entry) = self.mapping(entry, &["to", "via"], &entry_path).cloned() else {
                                continue;
                            };
                            if entry.is_empty() {
                                self.error(&entry_path, "An allowed form gives `to`, `via` or both");
                            }
                            let to = entry.get("to").and_then(|to| match to {
                                Value::Object(lookup) if lookup.contains_key("table") => {
                                    self.lookup(lookup, &format!("{entry_path}/to")).map(Target::Lookup)
                                }
                                other => self.entity_ref(other, &format!("{entry_path}/to")).map(Target::Entities),
                            });
                            let via = entry
                                .get("via")
                                .and_then(|via| self.relationship_ref(via, &format!("{entry_path}/via")));
                            allow.push(Allow { to, via });
                        }
                    }
                    _ => self.error(&at("allow"), "Expected a non-empty list of allowed forms"),
                }
                Body::Only { scope: scope?, allow }
            }
            "values" => {
                let select = required(self, "select")?;
                let select = self.entity_ref(&select, &at("select"));
                let field = self.field_path(fields.get("field"), &at("field"));
                let mode = match (fields.get("none-of"), fields.get("subset-of")) {
                    (Some(values), None) => self.scalars(values, &at("none-of")).map(ValuesMode::NoneOf),
                    (None, Some(values)) => self.scalars(values, &at("subset-of")).map(ValuesMode::SubsetOf),
                    _ => {
                        self.error(path, "`values` takes exactly one of `none-of` and `subset-of`");
                        None
                    }
                };
                Body::Values {
                    select: select?,
                    field: field?,
                    mode: mode?,
                }
            }
            "must" => {
                // The selector and the expression are each read whatever the other's problems, so an editor sees the
                // expression while the selector is being written.
                let select = required(self, "select").and_then(|select| {
                    if relational {
                        self.selection(&select, &at("select")).map(MustSelect::Relationships)
                    } else {
                        self.entity_ref(&select, &at("select")).map(MustSelect::Entities)
                    }
                });
                let variables = if relational { RELATIONSHIP } else { ITEM };
                let expression =
                    required(self, "expression").and_then(|expression| self.expression(&expression, &at("expression"), variables));
                Body::Must {
                    select: select?,
                    expression: expression?,
                }
            }
            "no-cycles" => Body::NoCycles {
                select: {
                    let select = required(self, "select")?;
                    self.selection(&select, &at("select"))?
                },
            },
            _ => {
                let select = required(self, "select")?;
                let select = self.entity_ref(&select, &at("select"));
                let field = self.field_path(fields.get("field"), &at("field"));
                Body::SameValue {
                    select: select?,
                    field: field?,
                }
            }
        };
        Some((body, message))
    }
}
