//! PostgreSQL cascading drops of primary and unique key constraints.

use super::Applier;
use super::lookup::drop_matches;
use crate::dialect::Dialect;
use crate::schema::{Constraint, ForeignKey, same};
use serde_json::{Value, json};

const REFERENCE_CANDIDATES: &str = "\0sql-ddl:reference-candidates";
const KEY_ID: &str = "\0sql-ddl:key-id";
const LAST_KEY_ID: &str = "\0sql-ddl:last-key-id";

impl Applier<'_, '_, '_> {
    pub(super) fn add_foreign_keys(&mut self, mut keys: Vec<ForeignKey>) {
        for key in &mut keys {
            self.record_reference_candidates(key);
        }
        self.schema.foreign_keys.extend(keys);
    }

    /// Take the snapshot when the foreign key is declared. Later indexes cannot change its binding.
    pub(super) fn record_reference_candidates(&mut self, key: &mut ForeignKey) {
        if self.dialect != Dialect::Postgres {
            return;
        }
        let Some(at) = self.schema.find(&key.to) else { return };
        // A name can be reused on the same source line after a rename. Bind to the
        // constraint itself; the counter and IDs live only until Schema::finish.
        let target = &mut self.schema.tables[at];
        let mut last = target.data.get(LAST_KEY_ID).and_then(Value::as_u64).unwrap_or_default();
        let mut candidates = Vec::new();
        for candidate in &mut target.constraints {
            if supports_reference(candidate, key) {
                let id = candidate.data.entry(KEY_ID).or_insert_with(|| {
                    last += 1;
                    json!(last)
                });
                candidates.push(id.clone());
            }
        }
        target.data.insert(LAST_KEY_ID.to_owned(), json!(last));
        key.data.insert(REFERENCE_CANDIDATES.to_owned(), Value::Array(candidates));
    }

    /// PostgreSQL drops foreign keys that depend on this primary or unique key.
    pub(super) fn drop_constraint_cascade(&mut self, table: &str, name: &str, if_exists: bool, line: usize) -> bool {
        let mut ambiguous = false;
        if let Some(at) = self.schema.find(table)
            && let target = &self.schema.tables[at]
            && let Some(dropped) = target
                .constraints
                .iter()
                .find(|c| !c.standalone_index() && drop_matches(c, &target.name, name, target.case_insensitive))
        {
            let dropped_id = dropped.data.get(KEY_ID);
            self.schema.foreign_keys.retain(|key| {
                if !same(&key.to, &target.name, self.schema.case_insensitive) {
                    return true;
                }
                let Some(candidates) = key.data.get(REFERENCE_CANDIDATES).and_then(Value::as_array) else {
                    ambiguous |= supports_reference(dropped, key);
                    return true;
                };
                if !dropped_id.is_some_and(|id| candidates.contains(id)) {
                    return true;
                }
                // Later additions cannot support an existing FK. Earlier drops,
                // however, can eliminate all other declaration-time candidates.
                let multiple = candidates
                    .iter()
                    .any(|id| Some(id) != dropped_id && target.constraints.iter().any(|c| c.data.get(KEY_ID) == Some(id)));
                ambiguous |= multiple;
                multiple
            });
        }
        if ambiguous {
            self.note(
                line,
                format!("drops constraint {name} of {table} with CASCADE but cannot determine which unique key supports a foreign key"),
            );
        }
        self.drop_constraint(table, name, if_exists, line)
    }
}

fn supports_reference(constraint: &Constraint, key: &ForeignKey) -> bool {
    if !matches!(constraint.kind, "primary-key" | "unique")
        || constraint.columns.is_empty()
        || ["where", "expression", "deferrable"]
            .iter()
            .any(|option| constraint.data.contains_key(*option))
    {
        return false;
    }
    if key.references.is_empty() {
        return constraint.kind == "primary-key";
    }
    constraint.columns.len() == key.references.len() && key.references.iter().all(|column| constraint.columns.contains(column))
}
