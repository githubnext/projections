//! Build `database/v0` extractions: tables, columns and constraints joined by `contains`, `constrains`, `references`,
//! `foreign-key` and `many-to-many` relationships, the graph the built-in schema extractors write.
//!
//! An [`Emitter`] collects the items and owns how they join: a constraint is contained by its table and constrains
//! each of its columns the table has, and a foreign key references its target table and links each of its columns to
//! the one it references, when both tables have them. An adapter resolves what it reads (which table a model maps,
//! which columns a key names, what a constraint is called) and passes resolved IDs, evidence and confidence; the
//! emitter never names or resolves anything itself.
//!
//! ```
//! use projections_extractor_sdk::database::{Constraint, Emitter, ForeignKey, Origin, Table, item_id};
//! use serde_json::{Map, json};
//!
//! struct Card {
//!     id: String,
//!     columns: Vec<&'static str>,
//! }
//!
//! impl Table for Card {
//!     fn id(&self) -> &str {
//!         &self.id
//!     }
//!     fn has_column(&self, name: &str) -> bool {
//!         self.columns.contains(&name)
//!     }
//! }
//!
//! let users = Card { id: item_id("table", &["users"]), columns: vec!["id"] };
//! let posts = Card { id: item_id("table", &["posts"]), columns: vec!["id", "user_id"] };
//! let origin = Origin::new("my-schema", "schema.sql", 1);
//! let mut emitter = Emitter::new();
//! for table in [&users, &posts] {
//!     emitter.entity("table", table.id.clone(), &table.id, json!({}), origin);
//!     for name in &table.columns {
//!         emitter.column(table, name, Map::from_iter([("type".into(), json!("integer"))]), origin);
//!     }
//!     emitter.constraint(table, Constraint::primary_key(&["id".to_owned()]), origin);
//! }
//! let (columns, references) = (["user_id".to_owned()], ["id".to_owned()]);
//! emitter.foreign_key(&posts, ForeignKey::new(&columns, &references, Some(&users), users.id()), origin);
//! let (entities, relationships) = emitter.finish();
//! assert_eq!(entities.len(), 8);
//! assert!(relationships.iter().any(|relationship| relationship["kind"] == "foreign-key"));
//! ```

use crate::{percent, stable};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// The ID of an item of `kind`: `<kind>:` and its percent-encoded `parts`, joined with `/`.
pub fn item_id(kind: &str, parts: &[&str]) -> String {
    format!("{kind}:{}", parts.iter().map(|part| percent(part)).collect::<Vec<_>>().join("/"))
}

/// The ID of the column `column` of the table `table` (a table's ID): `column:<table>/<column>`.
pub fn column_id(table: &str, column: &str) -> String {
    item_id("column", &[table, column])
}

/// How sure an extractor is of an item, as `database/v0` writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confidence {
    /// Read from what the source declares.
    Authoritative,
    /// Worked out from what it declares, such as a foreign key a column's name implies.
    Derived,
    /// Guessed.
    Inferred,
}

impl Confidence {
    /// The name an extraction writes: `authoritative`, `derived` or `inferred`.
    pub fn name(self) -> &'static str {
        match self {
            Confidence::Authoritative => "authoritative",
            Confidence::Derived => "derived",
            Confidence::Inferred => "inferred",
        }
    }
}

/// Where an item comes from: its evidence's kind (the extractor's name, say), the file and line it was read from, and
/// how sure the extractor is of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Origin<'a> {
    pub evidence: &'a str,
    pub source: &'a str,
    pub line: usize,
    pub confidence: Confidence,
}

impl<'a> Origin<'a> {
    /// An authoritative item read from `source` at `line`, with evidence of kind `evidence`.
    pub fn new(evidence: &'a str, source: &'a str, line: usize) -> Self {
        Origin {
            evidence,
            source,
            line,
            confidence: Confidence::Authoritative,
        }
    }

    /// The same origin, with `confidence`.
    pub fn with_confidence(self, confidence: Confidence) -> Self {
        Origin { confidence, ..self }
    }

    fn evidence(&self) -> Value {
        json!([{"kind": self.evidence, "source": self.source, "location": {"line": self.line}}])
    }
}

/// A table as its constraints see it: its ID, and whether it has a column. A constraint constrains, and a foreign key
/// links, only the columns their tables have.
pub trait Table {
    /// The table's item ID.
    fn id(&self) -> &str;
    /// Whether the table has a column named `name`.
    fn has_column(&self, name: &str) -> bool;
}

/// A constraint on a table's `columns`: a primary key, a unique key, an index or a check. Its ID is
/// `constraint:<table>/<kind>/<discriminator…>`, each part percent-encoded, so `discriminator` is what tells two
/// constraints of one kind on one table apart: a database name, or the columns ([`stable`]) when there's none.
#[derive(Debug, Clone, PartialEq)]
pub struct Constraint<'a> {
    pub kind: &'a str,
    pub discriminator: Vec<String>,
    pub label: String,
    pub columns: &'a [String],
    /// What its data holds besides its `table`, `type` and `columns`.
    pub data: Map<String, Value>,
}

impl<'a> Constraint<'a> {
    /// A constraint of `kind` on `columns`, told apart by `discriminator` and labelled `label`.
    pub fn new(kind: &'a str, discriminator: impl Into<String>, label: impl Into<String>, columns: &'a [String]) -> Self {
        Constraint {
            kind,
            discriminator: vec![discriminator.into()],
            label: label.into(),
            columns,
            data: Map::new(),
        }
    }

    /// The primary key on `columns`, in order: `primary-key (<columns>)`, told apart by its columns.
    pub fn primary_key(columns: &'a [String]) -> Self {
        let label = format!("{PRIMARY_KEY} ({})", columns.join(", "));
        Constraint::new(PRIMARY_KEY, stable(&json!(columns)), label, columns)
    }

    /// The same constraint, with `data` added to what its data holds.
    pub fn with_data(mut self, data: Map<String, Value>) -> Self {
        self.data.extend(data);
        self
    }
}

/// A constraint's `type` for a primary key.
pub const PRIMARY_KEY: &str = "primary-key";
/// A constraint's `type` for a foreign key.
pub const FOREIGN_KEY: &str = "foreign-key";

/// A foreign key from its table's `columns` to `target`'s `references`, paired by position. Its target is `None` when
/// the table it names isn't in the extraction: the constraint is still drawn, linked to nothing.
#[derive(Clone)]
pub struct ForeignKey<'a> {
    pub columns: &'a [String],
    pub references: &'a [String],
    pub target: Option<&'a dyn Table>,
    pub discriminator: Vec<String>,
    pub label: String,
    /// What its data holds besides its `table`, `type`, `columns`, `target` and `references`.
    pub data: Map<String, Value>,
}

impl<'a> ForeignKey<'a> {
    /// A foreign key from `columns` to `target`'s `references`, labelled `foreign-key (<columns>)` and told apart by
    /// its columns and `named`, what it names as its target: the target's ID, or the name it gives a table the
    /// extraction lacks.
    pub fn new(columns: &'a [String], references: &'a [String], target: Option<&'a dyn Table>, named: &str) -> Self {
        ForeignKey {
            columns,
            references,
            target,
            discriminator: vec![format!("{}/{named}", stable(&json!(columns)))],
            label: format!("{FOREIGN_KEY} ({})", columns.join(", ")),
            data: Map::new(),
        }
    }

    /// The same foreign key, with `data` added to what its data holds.
    pub fn with_data(mut self, data: Map<String, Value>) -> Self {
        self.data.extend(data);
        self
    }
}

/// The items of a `database/v0` extraction, in the order they were added. An item whose ID is already there is never
/// added twice: the first one stays, and the call that would add it returns `None`.
#[derive(Debug, Default)]
pub struct Emitter {
    entities: Vec<Value>,
    relationships: Vec<Value>,
    ids: BTreeSet<String>,
}

impl Emitter {
    /// No items yet.
    pub fn new() -> Self {
        Emitter::default()
    }

    /// Whether an item has the ID `id`.
    pub fn has(&self, id: &str) -> bool {
        self.ids.contains(id)
    }

    /// Adds an entity of `kind` with `id`, `label` and `data`, unless an item has its ID; its ID when it's added.
    pub fn entity(&mut self, kind: &str, id: String, label: &str, data: Value, origin: Origin) -> Option<String> {
        if !self.ids.insert(id.clone()) {
            return None;
        }
        self.entities.push(json!({
            "id": id, "kind": kind, "label": label, "data": data, "confidence": origin.confidence.name(),
            "evidence": origin.evidence(),
        }));
        Some(id)
    }

    /// Adds a relationship of `kind` from `from` to `to`, `<kind>:<from>/<to>/<discriminator>`, unless an item has its
    /// ID; its ID when it's added. Its `data` is written only when it holds something.
    pub fn relationship(
        &mut self,
        kind: &str,
        from: &str,
        to: &str,
        discriminator: &str,
        data: Map<String, Value>,
        origin: Origin,
    ) -> Option<String> {
        let id = item_id(kind, &[from, to, discriminator]);
        if !self.ids.insert(id.clone()) {
            return None;
        }
        let mut relationship = json!({
            "id": id, "kind": kind, "from": from, "to": to, "confidence": origin.confidence.name(),
            "evidence": origin.evidence(),
        });
        if !data.is_empty() {
            relationship["data"] = Value::Object(data);
        }
        self.relationships.push(relationship);
        Some(id)
    }

    /// Adds the column `name` of `table`, labelled with its name, its data `data` and its `table`, and the table's
    /// `contains` link to it; its ID when it's added.
    pub fn column(&mut self, table: &dyn Table, name: &str, data: Map<String, Value>, origin: Origin) -> Option<String> {
        let mut fields = Map::new();
        fields.insert("table".into(), json!(table.id()));
        fields.extend(data);
        let id = self.entity("column", column_id(table.id(), name), name, Value::Object(fields), origin)?;
        self.relationship("contains", table.id(), &id, "", Map::new(), origin);
        Some(id)
    }

    /// Adds `constraint` on `table`, the table's `contains` link to it and its `constrains` link to each of its
    /// columns the table has; its ID when it's added.
    pub fn constraint(&mut self, table: &dyn Table, constraint: Constraint, origin: Origin) -> Option<String> {
        let mut data = Map::new();
        data.insert("table".into(), json!(table.id()));
        data.insert("type".into(), json!(constraint.kind));
        data.insert("columns".into(), json!(constraint.columns));
        data.extend(constraint.data);
        let mut parts = vec![table.id(), constraint.kind];
        parts.extend(constraint.discriminator.iter().map(String::as_str));
        let id = self.entity(
            "constraint",
            item_id("constraint", &parts),
            &constraint.label,
            Value::Object(data),
            origin,
        )?;
        self.relationship("contains", table.id(), &id, "", Map::new(), origin);
        for name in constraint.columns.iter().filter(|name| table.has_column(name)) {
            self.relationship("constrains", &id, &column_id(table.id(), name), "", Map::new(), origin);
        }
        Some(id)
    }

    /// Adds `key` on `table` as a [`FOREIGN_KEY`] constraint ([`Emitter::constraint`]) and, when its target is in the
    /// extraction, its `references` link to the target and a `foreign-key` link from each of its columns to the one
    /// it references, where both tables have them; the constraint's ID when it's added.
    pub fn foreign_key(&mut self, table: &dyn Table, key: ForeignKey, origin: Origin) -> Option<String> {
        let mut data = Map::new();
        data.insert("target".into(), json!(key.target.map(Table::id)));
        data.insert("references".into(), json!(key.references));
        data.extend(key.data);
        let constraint = Constraint {
            kind: FOREIGN_KEY,
            discriminator: key.discriminator,
            label: key.label,
            columns: key.columns,
            data,
        };
        let id = self.constraint(table, constraint, origin)?;
        let Some(target) = key.target else {
            return Some(id);
        };
        self.relationship("references", &id, target.id(), "", Map::new(), origin);
        for (column, reference) in key.columns.iter().zip(key.references) {
            if table.has_column(column) && target.has_column(reference) {
                let (from, to) = (column_id(table.id(), column), column_id(target.id(), reference));
                self.relationship(FOREIGN_KEY, &from, &to, &id, Map::new(), origin);
            }
        }
        Some(id)
    }

    /// Adds the `many-to-many` link between the tables `a` and `b` through `through` (a join table's name), from the
    /// one whose ID sorts first, so either side declaring it adds the same link; its ID when it's added.
    pub fn many_to_many(&mut self, a: &str, b: &str, through: &str, data: Map<String, Value>, origin: Origin) -> Option<String> {
        let (from, to) = if a <= b { (a, b) } else { (b, a) };
        self.relationship("many-to-many", from, to, through, data, origin)
    }

    /// The entities and relationships, in the order they were added.
    pub fn finish(self) -> (Vec<Value>, Vec<Value>) {
        (self.entities, self.relationships)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Card {
        id: String,
        columns: &'static [&'static str],
    }

    impl Table for Card {
        fn id(&self) -> &str {
            &self.id
        }
        fn has_column(&self, name: &str) -> bool {
            self.columns.contains(&name)
        }
    }

    fn card(name: &str, columns: &'static [&'static str]) -> Card {
        Card {
            id: item_id("table", &[name]),
            columns,
        }
    }

    fn links(relationships: &[Value]) -> Vec<(String, String, String)> {
        relationships
            .iter()
            .map(|relationship| {
                let text = |key: &str| relationship[key].as_str().unwrap().to_owned();
                (text("kind"), text("from"), text("to"))
            })
            .collect()
    }

    const ORIGIN: Origin = Origin {
        evidence: "test",
        source: "schema.sql",
        line: 1,
        confidence: Confidence::Authoritative,
    };

    #[test]
    fn a_constraint_constrains_only_the_columns_its_table_has() {
        let users = card("users", &["email"]);
        let columns = ["email".to_owned(), "tenant".to_owned()];
        let mut emitter = Emitter::new();
        let id = emitter
            .constraint(&users, Constraint::new("unique", "users_email", "users_email", &columns), ORIGIN)
            .unwrap();
        assert_eq!(id, "constraint:table%3Ausers/unique/users_email");
        // The same constraint again is no second item.
        assert!(
            emitter
                .constraint(&users, Constraint::new("unique", "users_email", "users_email", &columns), ORIGIN)
                .is_none()
        );
        let (entities, relationships) = emitter.finish();
        assert_eq!(entities.len(), 1);
        assert_eq!(
            entities[0]["data"],
            json!({"table": "table:users", "type": "unique", "columns": ["email", "tenant"]})
        );
        assert_eq!(
            links(&relationships),
            [
                ("contains".into(), "table:users".into(), id.clone()),
                ("constrains".into(), id, "column:table%3Ausers/email".into()),
            ]
        );
    }

    #[test]
    fn a_foreign_key_links_the_columns_both_tables_have_and_one_to_a_missing_table_only_its_own() {
        let accounts = card("accounts", &["id"]);
        let posts = card("posts", &["account_id", "tenant_id"]);
        let (columns, references) = (
            ["account_id".to_owned(), "tenant_id".to_owned()],
            ["id".to_owned(), "tenant_id".to_owned()],
        );
        let mut emitter = Emitter::new();
        let key = ForeignKey::new(&columns, &references, Some(&accounts), accounts.id());
        let id = emitter
            .foreign_key(&posts, key, ORIGIN.with_confidence(Confidence::Derived))
            .unwrap();
        let orphan = ForeignKey::new(&columns[..1], &references[..1], None, "Billing.Account");
        let orphan = emitter.foreign_key(&posts, orphan, ORIGIN).unwrap();
        let (entities, relationships) = emitter.finish();
        assert_eq!(entities[0]["confidence"], "derived");
        assert_eq!(entities[0]["label"], "foreign-key (account_id, tenant_id)");
        assert_eq!(entities[0]["data"]["target"], "table:accounts");
        assert_eq!(entities[1]["data"]["target"], Value::Null);
        assert_eq!(
            links(&relationships),
            [
                ("contains".into(), "table:posts".into(), id.clone()),
                ("constrains".into(), id.clone(), "column:table%3Aposts/account_id".into()),
                ("constrains".into(), id.clone(), "column:table%3Aposts/tenant_id".into()),
                ("references".into(), id.clone(), "table:accounts".into()),
                (
                    "foreign-key".into(),
                    "column:table%3Aposts/account_id".into(),
                    "column:table%3Aaccounts/id".into()
                ),
                ("contains".into(), "table:posts".into(), orphan.clone()),
                ("constrains".into(), orphan, "column:table%3Aposts/account_id".into()),
            ]
        );
    }

    #[test]
    fn a_many_to_many_link_is_the_same_from_either_side() {
        let mut emitter = Emitter::new();
        assert!(emitter.many_to_many("table:b", "table:a", "a_b", Map::new(), ORIGIN).is_some());
        assert!(emitter.many_to_many("table:a", "table:b", "a_b", Map::new(), ORIGIN).is_none());
        let (_, relationships) = emitter.finish();
        assert_eq!(links(&relationships), [("many-to-many".into(), "table:a".into(), "table:b".into())]);
    }
}
