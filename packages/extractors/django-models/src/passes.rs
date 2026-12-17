//! Passes: the steps that draw the extraction from the facts. [`defaults`] is the `django-schema` built-in; an
//! extension is the defaults with passes of its own put before or after a named one, or one replaced.

use crate::constants::{
    AUTHORITY, CONTAINS, FOREIGN_KEY, FRAMEWORK, LIMITATIONS, PASS_CONSTRAINTS, PASS_METADATA, PASS_RELATIONS, PASS_TABLES, REFERENCES,
    RELATION,
};
use crate::facts::{Field, Model};
use crate::schema::{Graph, Schema, column_id, table_id};
use anyhow::{Result, bail};
use serde_json::{Map, Value, json};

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

/// The `django-schema` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes(vec![
        Pass::new(PASS_TABLES, tables),
        Pass::new(PASS_CONSTRAINTS, constraints),
        Pass::new(PASS_RELATIONS, relations),
        Pass::new(PASS_METADATA, metadata),
    ])
}

/// Draws each model's table, its columns, and each column's own key: its primary key, its unique key, or its index.
pub fn tables(schema: &mut Schema) -> Result<()> {
    for model in &schema.facts.models {
        table(&mut schema.graph, model)?;
    }
    Ok(())
}

/// Draws `model`'s table, its columns and their single-column keys.
pub fn table(graph: &mut Graph, model: &Model) -> Result<()> {
    let table = table_id(&model.table);
    let data = json!({
        "managed": model.managed, "autoCreated": model.auto_created,
        "tablespace": model.tablespace, "comment": model.comment,
    });
    graph.add_entity(crate::constants::TABLE, &table, &model.table, data, model)?;
    for field in &model.fields {
        column(graph, model, field)?;
    }
    Ok(())
}

/// Draws `field`'s column of `model`'s table, and its own key.
pub fn column(graph: &mut Graph, model: &Model, field: &Field) -> Result<()> {
    let table = table_id(&model.table);
    let id = column_id(&model.table, &field.column);
    let mut data = field.data.clone();
    data.insert("table".into(), json!(table));
    graph.add_entity(crate::constants::COLUMN, &id, &field.column, Value::Object(data), model)?;
    graph.link(CONTAINS, &table, &id, "");
    let columns = [field.column.clone()];
    if field.primary_key {
        graph.constraint(model, "primary-key", &columns, None, Map::new())?;
    } else if field.unique {
        graph.constraint(model, "unique", &columns, None, Map::new())?;
    }
    if field.db_index && !field.unique {
        graph.constraint(model, "index", &columns, None, Map::new())?;
    }
    Ok(())
}

/// Draws each model's composite primary key, `unique_together` and `index_together` groups, indexes and constraints.
/// A failure names the model.
pub fn constraints(schema: &mut Schema) -> Result<()> {
    for model in &schema.facts.models {
        if let Err(error) = declared(&mut schema.graph, model) {
            bail!("{}: {error:#}", model.label);
        }
    }
    Ok(())
}

/// Draws the keys, indexes and constraints `model` declares.
fn declared(graph: &mut Graph, model: &Model) -> Result<()> {
    if let Some(columns) = &model.primary_key {
        graph.constraint(model, "primary-key", columns, None, Map::new())?;
    }
    for group in &model.unique_together {
        graph.constraint(model, "unique", group, None, Map::new())?;
    }
    for group in &model.index_together {
        graph.constraint(model, "index", group, None, Map::new())?;
    }
    for index in &model.indexes {
        let mut options = Map::new();
        options.insert("definition".into(), index.definition.clone());
        options.insert("orders".into(), json!(index.orders));
        graph.constraint(model, "index", &index.columns, Some(&index.name), options)?;
    }
    for constraint in &model.constraints {
        let mut options = Map::new();
        options.insert("definition".into(), constraint.definition.clone());
        graph.constraint(model, &constraint.kind, &constraint.columns, Some(&constraint.name), options)?;
    }
    Ok(())
}

/// Draws each model's foreign keys (`foreign-key`) and the relations only Django's ORM knows (`relation`, for
/// `db_constraint=False`): a key and its links to the table and the columns it references. A key to a model whose
/// app the inputs don't keep names its table, but links to none.
pub fn relations(schema: &mut Schema) -> Result<()> {
    for model in &schema.facts.models {
        for relation in &model.relations {
            let kind = if relation.database_constraint { FOREIGN_KEY } else { RELATION };
            let mut options = Map::new();
            options.insert("target".into(), json!(table_id(&relation.target.table)));
            options.insert("references".into(), json!(relation.references));
            options.insert("databaseConstraint".into(), json!(relation.database_constraint));
            options.insert("onDelete".into(), relation.on_delete.clone());
            let key = schema.graph.constraint(model, kind, &relation.columns, None, options)?;
            if !relation.target.selected {
                continue;
            }
            schema.graph.link(REFERENCES, &key, &table_id(&relation.target.table), "");
            for pair in &relation.pairs {
                let from = column_id(&pair.table, &pair.column);
                let to = column_id(&pair.target_table, &pair.target_column);
                schema.graph.link(kind, &from, &to, &key);
            }
        }
    }
    Ok(())
}

/// Writes the metadata: the framework and its versions, the settings, the database backend and what the extraction
/// is not ([`LIMITATIONS`], the apps it keeps, and each value recorded as null).
pub fn metadata(schema: &mut Schema) -> Result<()> {
    let facts = &schema.facts;
    let mut limitations: Vec<String> = LIMITATIONS.iter().map(|limitation| (*limitation).to_owned()).collect();
    if let Some(apps) = &facts.apps {
        limitations.push(format!(
            "Only the apps inputs.apps names ({}); keys to other apps' tables name their table but link to none.",
            apps.join(", ")
        ));
    }
    let mut recorded = facts.limitations.clone();
    recorded.sort();
    limitations.extend(recorded);
    let metadata = json!({
        "framework": FRAMEWORK, "frameworkVersion": facts.django, "pythonVersion": facts.python,
        "authority": AUTHORITY, "settings": facts.settings, "backend": facts.backend, "limitations": limitations,
    });
    if let Value::Object(metadata) = metadata {
        schema.metadata.extend(metadata);
    }
    Ok(())
}
