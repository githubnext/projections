//! Passes: the steps that draw the extraction from the facts. [`defaults`] is the `efcore-schema` built-in; an
//! extension is the defaults with passes of its own put before or after a named one, or one replaced.

use crate::constants::{
    CHECK_CONSTRAINT, COLUMN, CONSTRAINT, CONTAINS, INDEX, INDEX_COLUMN, KEY_COLUMN, LIMITATION, PASS_CHECKS, PASS_INDEXES, PASS_KEYS,
    PASS_LIMITATIONS, PASS_RELATIONS, PASS_TABLES, PRIMARY_KEY, RELATION, TABLE, UNIQUE_KEY,
};
use crate::schema::{Schema, column_id, part_id, table_id};
use anyhow::{Result, bail};
use serde_json::{Map, json};

/// How a pass runs.
type Run = dyn Fn(&mut Schema) -> Result<()>;

/// One named step of a composition.
pub struct Pass {
    pub name: String,
    run: Box<Run>,
}

impl Pass {
    /// A pass named `name` that runs `run`.
    pub fn new(name: &str, run: impl Fn(&mut Schema) -> Result<()> + 'static) -> Self {
        Pass {
            name: name.to_owned(),
            run: Box::new(run),
        }
    }

    /// Runs it over `schema`. Its failure is the extraction's, as it is.
    pub(crate) fn run(&self, schema: &mut Schema) -> Result<()> {
        (self.run)(schema)
    }
}

/// An ordered composition.
#[derive(Default)]
pub struct Passes(pub Vec<Pass>);

impl Passes {
    fn index(&self, name: &str) -> Option<usize> {
        self.0.iter().position(|pass| pass.name == name)
    }

    /// A pass that fails the composition: it was to put a pass `place` (before, after, …) one named `name` it lacks.
    fn missing(mut self, place: &str, name: &str) -> Self {
        let names: Vec<String> = self.0.iter().map(|pass| pass.name.clone()).collect();
        let (place, name) = (place.to_owned(), name.to_owned());
        self.0.push(Pass::new(&format!("missing {name}"), move |_| {
            bail!(
                "the composition was to run a pass {place} `{name}`, which it doesn't have; its passes are {}",
                names.join(", ")
            )
        }));
        self
    }

    /// These passes with `add` inserted before the one named `name`. Without one, the composition fails when it runs,
    /// naming the passes it has.
    pub fn before(mut self, name: &str, add: impl IntoIterator<Item = Pass>) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("before", name);
        };
        self.0.splice(at..at, add);
        self
    }

    /// These passes with `add` inserted after the one named `name`. Without one, the composition fails when it runs.
    pub fn after(mut self, name: &str, add: impl IntoIterator<Item = Pass>) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("after", name);
        };
        self.0.splice(at + 1..at + 1, add);
        self
    }

    /// These passes with the one named `name` replaced by `with`. Without one, the composition fails when it runs.
    pub fn replace(mut self, name: &str, with: Pass) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("in place of", name);
        };
        self.0[at] = with;
        self
    }

    /// These passes without the one named `name`. Without one, the composition fails when it runs.
    pub fn without(mut self, name: &str) -> Self {
        let Some(at) = self.index(name) else {
            return self.missing("without", name);
        };
        self.0.remove(at);
        self
    }

    /// Runs each pass over `schema`, in order.
    pub fn run(&self, schema: &mut Schema) -> Result<()> {
        self.0.iter().try_for_each(|pass| pass.run(schema))
    }
}

/// The `efcore-schema` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes(vec![
        Pass::new(PASS_TABLES, tables),
        Pass::new(PASS_KEYS, keys),
        Pass::new(PASS_INDEXES, indexes),
        Pass::new(PASS_CHECKS, checks),
        Pass::new(PASS_RELATIONS, relations),
        Pass::new(PASS_LIMITATIONS, limitations),
    ])
}

/// Draws each table (its name, schema and comment) and its columns, each with its `contains` link from the table.
pub fn tables(schema: &mut Schema) -> Result<()> {
    for table in &schema.facts.tables {
        let id = table.id();
        let data = json!({"name": table.name, "schema": table.schema, "comment": table.comment});
        schema.graph.add_entity(&id, TABLE, &table.label(), data)?;
        for column in &table.columns {
            let column_id = column_id(&id, &column.name);
            schema
                .graph
                .add_entity(&column_id, COLUMN, &column.name, column.data.clone().into())?;
            schema.graph.link(CONTAINS, &id, &column_id);
        }
    }
    Ok(())
}

/// Draws each table's primary key and unique keys, each with its `constraint` link from the table and a `key-column`
/// link to each of its columns.
pub fn keys(schema: &mut Schema) -> Result<()> {
    for table in &schema.facts.tables {
        let id = table.id();
        for key in &table.keys {
            let key_id = part_id(&id, "key", &key.name);
            let kind = if key.primary { PRIMARY_KEY } else { UNIQUE_KEY };
            schema.graph.add_entity(&key_id, kind, &key.name, json!({"columns": key.columns}))?;
            schema.graph.link(CONSTRAINT, &id, &key_id);
            for column in &key.columns {
                schema.graph.link(KEY_COLUMN, &key_id, &column_id(&id, column));
            }
        }
    }
    Ok(())
}

/// Draws each table's indexes (their columns, uniqueness, filter and sort orders), each with its `index` link from the
/// table and an `index-column` link to each of its columns.
pub fn indexes(schema: &mut Schema) -> Result<()> {
    for table in &schema.facts.tables {
        let id = table.id();
        for index in &table.indexes {
            let index_id = part_id(&id, "index", &index.name);
            let data = json!({"columns": index.columns, "unique": index.unique, "filter": index.filter, "descending": index.descending});
            schema.graph.add_entity(&index_id, INDEX, &index.name, data)?;
            schema.graph.link(INDEX, &id, &index_id);
            for column in &index.columns {
                schema.graph.link(INDEX_COLUMN, &index_id, &column_id(&id, column));
            }
        }
    }
    Ok(())
}

/// Draws each table's check constraints, each with its `constraint` link from the table.
pub fn checks(schema: &mut Schema) -> Result<()> {
    for table in &schema.facts.tables {
        let id = table.id();
        for check in &table.checks {
            let check_id = part_id(&id, "check", &check.name);
            schema
                .graph
                .add_entity(&check_id, CHECK_CONSTRAINT, &check.name, json!({"sql": check.sql}))?;
            schema.graph.link(CONSTRAINT, &id, &check_id);
        }
    }
    Ok(())
}

/// Draws each foreign key as a `relation` from its table to the table it references, with its columns, the columns
/// they reference, its delete behavior and its name.
pub fn relations(schema: &mut Schema) -> Result<()> {
    for table in &schema.facts.tables {
        let id = table.id();
        for key in &table.foreign_keys {
            let principal = table_id(key.principal_table.schema.as_deref(), &key.principal_table.name);
            let mut data = Map::new();
            data.insert("columns".into(), json!(key.columns));
            data.insert("principalColumns".into(), json!(key.principal_columns));
            data.insert("onDelete".into(), json!(key.on_delete));
            data.insert("name".into(), json!(key.name));
            schema
                .graph
                .relationship(&part_id(&id, "foreign-key", &key.name), RELATION, &id, &principal, data);
        }
    }
    Ok(())
}

/// Writes what the extraction is not ([`LIMITATION`]).
pub fn limitations(schema: &mut Schema) -> Result<()> {
    schema.metadata.insert("limitations".into(), json!([LIMITATION]));
    Ok(())
}
