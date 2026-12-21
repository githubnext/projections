//! Stages: the steps that draw the extraction from the facts. [`defaults`] is the `django-schema` built-in; an
//! extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::Options;
use crate::constants::{
    AUTHORITY, CONTAINS, FOREIGN_KEY, FRAMEWORK, LIMITATIONS, REFERENCES, RELATION, STAGE_CONSTRAINTS, STAGE_METADATA, STAGE_RELATIONS,
    STAGE_TABLES,
};
use crate::facts::{Field, Model};
use crate::schema::{Graph, Schema, column_id, table_id};
use anyhow::{Result, bail};
use projections_extractor_sdk::pipeline;
use serde_json::{Map, Value, json};

/// One named step of a composition.
pub type Stage = pipeline::Stage<pipeline::Plain<Schema>>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<pipeline::Plain<Schema>>;

/// The tables stage ([`STAGE_TABLES`]): each model's table, its columns and their own keys ([`tables`]).
pub fn tables_stage() -> Stage {
    Stage::new(STAGE_TABLES, tables)
}

/// The constraints stage ([`STAGE_CONSTRAINTS`]): the keys, indexes and constraints each model declares
/// ([`constraints`]).
pub fn constraints_stage() -> Stage {
    Stage::new(STAGE_CONSTRAINTS, constraints)
}

/// The relations stage ([`STAGE_RELATIONS`]): each model's foreign keys and relations ([`relations`]).
pub fn relations_stage() -> Stage {
    Stage::new(STAGE_RELATIONS, relations)
}

/// The metadata stage ([`STAGE_METADATA`]): the extraction's metadata ([`metadata`]).
pub fn metadata_stage() -> Stage {
    Stage::new(STAGE_METADATA, metadata)
}

/// The `django-schema` built-in: its stages, in order. None takes a part of the [`Options`], which say how
/// [`crate::read`] runs the helper.
pub fn defaults(_options: &Options) -> Pipeline {
    Pipeline::from(vec![tables_stage(), constraints_stage(), relations_stage(), metadata_stage()])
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
