//! A Prisma 8 contract (`contract.json`) resolved into the data model a Prisma 7 schema with the same tables resolves
//! to: each table a model, by its domain model's name, and each column a field, with the Prisma scalar its codec reads
//! ([`types`]) and the default it has ([`defaults`]). So it draws with the IDs and data the schema's draw, and a
//! project moving from Prisma 7 to Prisma 8 keeps its history. An implicit many-to-many relation's join table
//! (`_TagToUser`, on columns `A` and `B`) is the relation, as a Prisma 7 schema declares it, not a table.
//!
//! The format: https://github.com/prisma/orm/blob/main/docs/architecture%20docs/subsystems/1.%20Data%20Contract.md

mod defaults;
mod types;

use super::types::{Enum, Index, IndexField, IndexKind, Kind, Model, ModelField, Relation, Schema};
use crate::parse::{Arity, Span};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Where every item of a contract is: the contract file, which records no lines.
const SPAN: Span = Span { file: 0, line: 0 };

/// The namespaces Prisma 8 binds late, to the database's default schema: `unbound`, and `__unbound__` as earlier
/// releases spell it.
const UNBOUND: [&str; 2] = ["unbound", "__unbound__"];

/// The contract's index type for a full-text index, which isn't an access method.
const FULL_TEXT: &str = "fullText";

/// The columns Prisma names an implicit many-to-many relation's join table's two foreign keys.
const JOIN_COLUMNS: [&str; 2] = ["A", "B"];

type Object = Map<String, Value>;

/// A table's or enum's place: its storage namespace and name.
type Place = (String, String);

fn entries<'a>(value: Option<&'a Value>) -> impl Iterator<Item = (&'a String, &'a Value)> {
    value.and_then(Value::as_object).into_iter().flatten()
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key)?.as_str()
}

fn texts(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
}

/// A value of an enum as the database stores it: a string as it is, any other value as its JSON.
fn stored_text(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_owned)
}

/// Prisma 7's spelling of a referential action; one the contract leaves out is the SQL default, `NoAction`.
fn action(value: Option<&str>) -> String {
    match value.unwrap_or("noAction") {
        "cascade" => "Cascade".to_owned(),
        "restrict" => "Restrict".to_owned(),
        "noAction" => "NoAction".to_owned(),
        "setNull" => "SetNull".to_owned(),
        "setDefault" => "SetDefault".to_owned(),
        other => other.to_owned(),
    }
}

/// Prisma 7's spelling of an index's access method; the contract writes it in lowercase.
fn algorithm(method: &str) -> String {
    match method {
        "btree" => "BTree".to_owned(),
        "hash" => "Hash".to_owned(),
        "gist" => "Gist".to_owned(),
        "gin" => "Gin".to_owned(),
        "spgist" => "SpGist".to_owned(),
        "brin" => "Brin".to_owned(),
        other => other.to_owned(),
    }
}

/// An index column's order, as a field's `sort`: its direction, then its nulls placement.
fn sort(direction: Option<&str>, nulls: Option<&str>) -> Result<Option<&'static str>, String> {
    Ok(Some(match (direction, nulls) {
        (None, None) => return Ok(None),
        (Some("asc"), None) => "asc",
        (Some("desc"), None) => "desc",
        (None, Some("first")) => "nulls first",
        (None, Some("last")) => "nulls last",
        (Some("asc"), Some("first")) => "asc nulls first",
        (Some("asc"), Some("last")) => "asc nulls last",
        (Some("desc"), Some("first")) => "desc nulls first",
        (Some("desc"), Some("last")) => "desc nulls last",
        _ => return Err(format!("an index column has an unknown order ({direction:?}, nulls {nulls:?})")),
    }))
}

/// The name Prisma 7 gives a key the schema names none for: `<table>_pkey`, `<table>_<columns>_key` or
/// `<table>_<columns>_idx`.
fn conventional(table: &str, columns: &[String], kind: IndexKind) -> String {
    match kind {
        IndexKind::Id => format!("{table}_pkey"),
        IndexKind::Unique => format!("{table}_{}_key", columns.join("_")),
        IndexKind::Normal | IndexKind::Fulltext => format!("{table}_{}_idx", columns.join("_")),
    }
}

/// What the contract's planes say of its storage, read once.
struct Reader<'c> {
    contract: &'c Value,
    target: &'c str,
    /// How many storage namespaces it has: a target without schemas (MySQL, SQLite) has one, the default.
    namespaces: usize,
    /// Each table's domain model: its name and value, by the table's place.
    models: BTreeMap<Place, (&'c str, &'c Value)>,
    /// What the client generates for each column, by namespace, table and column: on create and on update.
    generated: BTreeMap<(String, String, String), (Option<&'c Object>, Option<&'c Object>)>,
}

impl<'c> Reader<'c> {
    fn new(contract: &'c Value) -> Self {
        let mut models = BTreeMap::new();
        for (namespace, entries_) in entries(contract.pointer("/domain/namespaces")) {
            for (name, model) in entries(entries_.get("models")) {
                let storage = model.get("storage");
                let place_namespace = storage.and_then(|s| text(s, "namespaceId")).unwrap_or(namespace);
                if let Some(table) = storage.and_then(|s| text(s, "table")) {
                    models.insert((place_namespace.to_owned(), table.to_owned()), (name.as_str(), model));
                }
            }
        }
        let mut generated = BTreeMap::new();
        for entry in contract.pointer("/execution/mutations/defaults").and_then(Value::as_array).into_iter().flatten() {
            let Some(reference) = entry.get("ref") else { continue };
            let key = [text(reference, "namespace"), text(reference, "entry"), text(reference, "field")];
            if let [Some(namespace), Some(table), Some(column)] = key {
                let on = |key: &str| entry.get(key).and_then(Value::as_object);
                generated.insert((namespace.to_owned(), table.to_owned(), column.to_owned()), (on("onCreate"), on("onUpdate")));
            }
        }
        Reader {
            contract,
            target: text(contract, "target").unwrap_or_default(),
            namespaces: entries(contract.pointer("/storage/namespaces")).count(),
            models,
            generated,
        }
    }

    /// The database schema an item is in, as its ID names it: none for the target's default (PostgreSQL's `public`,
    /// the late-bound namespace, or a target's only one), as a Prisma 7 model that names none.
    fn namespace(&self, id: &str) -> Option<String> {
        let default = UNBOUND.contains(&id) || (self.target == "postgres" && id == "public") || (self.target != "postgres" && self.namespaces == 1);
        (!default).then(|| id.to_owned())
    }

    fn storage(&self) -> impl Iterator<Item = (&'c String, &'c Value)> {
        entries(self.contract.pointer("/storage/namespaces"))
    }

    fn tables(&self) -> impl Iterator<Item = (&'c String, &'c String, &'c Value)> {
        self.storage()
            .flat_map(|(namespace, value)| entries(value.pointer("/entries/table")).map(move |(name, table)| (namespace, name, table)))
    }
}

/// The enums: each database enum type, and each value set stored as anything else, with the index each value set's
/// columns read by its place.
fn enums(reader: &Reader) -> (Vec<Enum>, BTreeMap<Place, usize>) {
    // The database enum type each value set is stored as, from the columns that use it.
    let mut stored: BTreeMap<Place, String> = BTreeMap::new();
    for (_, _, table) in reader.tables() {
        for (_, column) in entries(table.get("columns")) {
            let set = column.get("valueSet");
            let place = set.and_then(|set| Some((text(set, "namespaceId")?.to_owned(), text(set, "entityName")?.to_owned())));
            if let (Some(place), Some(type_name)) = (place, column.pointer("/typeParams/typeName").and_then(Value::as_str)) {
                stored.insert(place, type_name.to_owned());
            }
        }
    }
    let (mut result, mut by_place) = (Vec::new(), BTreeMap::new());
    let mut push = |namespace: &str, name: &str, db_name: Option<&str>, members: Vec<String>, by_place: &mut BTreeMap<Place, usize>| {
        let names = reader.contract.pointer(&format!("/domain/namespaces/{}/enum/{}/members", pointer(namespace), pointer(name)));
        let values = members
            .into_iter()
            .map(|member| {
                let named = names.and_then(Value::as_array).into_iter().flatten().find(|m| m.get("value").map(stored_text).as_deref() == Some(&member));
                match named.and_then(|m| text(m, "name")) {
                    Some(name) if name != member => (name.to_owned(), Some(member)),
                    _ => (member, None),
                }
            })
            .collect();
        by_place.insert((namespace.to_owned(), name.to_owned()), result.len());
        result.push(Enum {
            name: name.to_owned(),
            db_name: db_name.filter(|db| *db != name).map(str::to_owned),
            namespace: reader.namespace(namespace),
            values,
            span: SPAN,
            docs: vec![],
        });
    };
    for (namespace, value) in reader.storage() {
        for (key, native) in entries(value.pointer("/entries/native_enum")) {
            let type_name = text(native, "typeName").unwrap_or(key);
            let set = stored.iter().find(|((n, _), t)| n == namespace && *t == type_name).map(|((_, set), _)| set.as_str());
            let members = native.get("members").and_then(Value::as_array).into_iter().flatten().map(stored_text).collect();
            push(namespace, set.unwrap_or(type_name), Some(type_name), members, &mut by_place);
        }
        for (name, set) in entries(value.pointer("/entries/valueSet")) {
            if by_place.contains_key(&(namespace.clone(), name.clone())) {
                continue;
            }
            let members = set.get("values").and_then(Value::as_array).into_iter().flatten().map(stored_text).collect();
            push(namespace, name, None, members, &mut by_place);
        }
    }
    (result, by_place)
}

/// A key of a JSON Pointer, escaped.
fn pointer(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

/// The implicit many-to-many relations' join tables: each one an N:M relation goes through, named `_<relation>`, on
/// columns `A` and `B` only.
fn join_tables(reader: &Reader) -> BTreeSet<Place> {
    let mut result = BTreeSet::new();
    for (_, model) in reader.models.values() {
        for (_, relation) in entries(model.get("relations")) {
            let through = relation.get("through");
            let place = through.and_then(|t| Some((text(t, "namespaceId")?.to_owned(), text(t, "table")?.to_owned())));
            if text(relation, "cardinality") == Some("N:M")
                && let Some(place) = place
            {
                result.insert(place);
            }
        }
    }
    result.retain(|(namespace, table)| {
        let columns: Option<Vec<&String>> = reader
            .contract
            .pointer(&format!("/storage/namespaces/{}/entries/table/{}/columns", pointer(namespace), pointer(table)))
            .and_then(Value::as_object)
            .map(|columns| columns.keys().collect());
        table.starts_with('_') && columns.is_some_and(|columns| columns.len() == JOIN_COLUMNS.len() && JOIN_COLUMNS.iter().all(|c| columns.iter().any(|k| k == c)))
    });
    result
}

/// A column as a field: by its domain field's name, with its scalar or enum, default and native type.
fn field(reader: &Reader, enums: &BTreeMap<Place, usize>, place: &Place, model: Option<&Value>, column: &str, value: &Value) -> ModelField {
    let named = model
        .and_then(|model| entries(model.pointer("/storage/fields")).find(|(_, f)| text(f, "column") == Some(column)))
        .map(|(name, _)| name.as_str());
    let codec = text(value, "codecId").unwrap_or_default();
    let data_type = text(value, "dataType");
    let scalar = types::scalar(codec, data_type);
    let set = value.get("valueSet");
    let enumeration = set.and_then(|set| {
        let namespace = text(set, "namespaceId")?.to_owned();
        enums.get(&(namespace, text(set, "entityName")?.to_owned())).copied()
    });
    let many = value.get("many").is_some();
    let arity = if many {
        Arity::List
    } else if value.get("nullable").and_then(Value::as_bool) == Some(true) {
        Arity::Optional
    } else {
        Arity::Required
    };
    let (on_create, on_update) = reader
        .generated
        .get(&(place.0.clone(), place.1.clone(), column.to_owned()))
        .copied()
        .unwrap_or_default();
    // `@updatedAt` generates the same value on create as on update: it is no default.
    let created = on_create.filter(|create| on_update.is_none_or(|update| update != *create));
    let default = match value.get("default").and_then(Value::as_object) {
        Some(stored) => defaults::stored(&scalar, stored),
        None => created.map(defaults::generated),
    };
    let native_type = match enumeration {
        Some(_) => None,
        None => types::native_type(reader.target, &scalar, data_type, value.get("typeParams").and_then(Value::as_object)),
    };
    let name = named.unwrap_or(column);
    ModelField {
        name: name.to_owned(),
        db_name: (name != column).then(|| column.to_owned()),
        kind: enumeration.map_or(Kind::Scalar(scalar), Kind::Enum),
        arity,
        ignored: false,
        default,
        native_type,
        updated_at: on_update.is_some(),
        relation: None,
        relation_args: None,
        span: SPAN,
        docs: vec![],
    }
}

/// The field of `model` stored in `column`.
fn field_of(model: &Model, column: &str) -> Result<String, String> {
    model
        .fields
        .iter()
        .find(|field| field.database_name() == column)
        .map(|field| field.name.clone())
        .ok_or_else(|| format!("a key of table {} is on column {column}, which the table doesn't have", model.database_name()))
}

/// A primary key, unique constraint or index of `model`'s table.
fn index(model: &Model, kind: IndexKind, value: &Value) -> Result<Index, String> {
    let mut fields = Vec::new();
    let mut columns = Vec::new();
    for column in value.get("columns").and_then(Value::as_array).into_iter().flatten() {
        let (name, sort) = match column {
            Value::String(name) => (name.as_str(), None),
            ordered => (
                text(ordered, "name").ok_or("an index column has no name")?,
                sort(text(ordered, "direction"), text(ordered, "nulls"))?,
            ),
        };
        columns.push(name.to_owned());
        fields.push(IndexField {
            name: field_of(model, name)?,
            sort,
            length: None,
            operator_class: None,
        });
    }
    let (name, prefix, expression) = (text(value, "name"), text(value, "prefix"), text(value, "expression"));
    let named = name.filter(|name| prefix.is_some() || expression.is_some() || *name != conventional(model.database_name(), &columns, kind));
    let method = text(value, "type");
    Ok(Index {
        kind,
        db_name: named.map(str::to_owned),
        fields,
        algorithm: method.filter(|method| *method != FULL_TEXT).map(algorithm),
        clustered: None,
        span: SPAN,
        prefix: prefix.map(str::to_owned),
        method: method.map(str::to_owned),
        predicate: text(value, "where").map(str::to_owned),
        expression: expression.map(str::to_owned),
    })
}

/// A table's primary key, unique constraints and indexes; a unique index is a unique constraint.
fn indexes(model: &Model, table: &Value) -> Result<Vec<Index>, String> {
    let mut result = Vec::new();
    if let Some(key) = table.get("primaryKey") {
        result.push(index(model, IndexKind::Id, key)?);
    }
    for key in table.get("uniques").and_then(Value::as_array).into_iter().flatten() {
        result.push(index(model, IndexKind::Unique, key)?);
    }
    for key in table.get("indexes").and_then(Value::as_array).into_iter().flatten() {
        let kind = if key.get("unique").and_then(Value::as_bool) == Some(true) {
            IndexKind::Unique
        } else if text(key, "type") == Some(FULL_TEXT) {
            IndexKind::Fulltext
        } else {
            IndexKind::Normal
        };
        result.push(index(model, kind, key)?);
    }
    Ok(result)
}

/// A relation field, of `kind`, for the relation `relation`.
fn relation_field(name: String, target: usize, arity: Arity, relation: Relation) -> ModelField {
    ModelField {
        name,
        db_name: None,
        kind: Kind::Relation(target),
        arity,
        ignored: false,
        default: None,
        native_type: None,
        updated_at: false,
        relation: Some(relation),
        relation_args: None,
        span: SPAN,
        docs: vec![],
    }
}

/// Each foreign key of the table at `index` as a relation field, by its domain relation's name when it has one.
fn foreign_keys(schema: &Schema, places: &BTreeMap<Place, usize>, index: usize, table: &Value, model: Option<&Value>) -> Result<Vec<ModelField>, String> {
    let mut result = Vec::new();
    for key in table.get("foreignKeys").and_then(Value::as_array).into_iter().flatten() {
        let target = key.get("target");
        let place = target.and_then(|t| Some((text(t, "namespaceId")?.to_owned(), text(t, "tableName")?.to_owned())));
        let Some(&target_index) = place.as_ref().and_then(|place| places.get(place)) else {
            continue;
        };
        let source = &schema.models[index];
        let fields = texts(key.pointer("/source/columns")).iter().map(|c| field_of(source, c)).collect::<Result<Vec<_>, _>>()?;
        let references = texts(target.and_then(|t| t.get("columns")))
            .iter()
            .map(|c| field_of(&schema.models[target_index], c))
            .collect::<Result<Vec<_>, _>>()?;
        let target_name = &schema.models[target_index].name;
        let domain = model.and_then(|model| {
            entries(model.get("relations")).find(|(_, relation)| {
                text(relation, "cardinality").is_some_and(|c| c.ends_with(":1"))
                    && relation.pointer("/to/model").and_then(Value::as_str) == Some(target_name)
                    && texts(relation.pointer("/on/localFields")) == fields
            })
        });
        let name = domain.map_or_else(
            || text(key, "name").map_or_else(|| format!("{}_{}_fkey", source.database_name(), fields.join("_")), str::to_owned),
            |(name, _)| name.clone(),
        );
        let relation = Relation {
            name: name.clone(),
            fields,
            references,
            on_delete: Some(action(text(key, "onDelete"))),
            on_update: Some(action(text(key, "onUpdate"))),
        };
        result.push(relation_field(name, target_index, Arity::Required, relation));
    }
    Ok(result)
}

/// Each implicit many-to-many relation of a model as a list relation field without fields, named as its join table
/// is (`_TagToUser` is `TagToUser`).
fn many_to_many(joins: &BTreeSet<Place>, by_model: &BTreeMap<(String, String), usize>, model: &Value) -> Vec<ModelField> {
    let mut result = Vec::new();
    for (name, relation) in entries(model.get("relations")) {
        let through = relation.get("through");
        let place = through.and_then(|t| Some((text(t, "namespaceId")?.to_owned(), text(t, "table")?.to_owned())));
        let target = relation.get("to").and_then(|to| Some((text(to, "namespace")?.to_owned(), text(to, "model")?.to_owned())));
        let (Some(place), Some(target)) = (place, target) else { continue };
        let Some(&target) = by_model.get(&target).filter(|_| joins.contains(&place)) else {
            continue;
        };
        let relation = Relation {
            name: place.1.strip_prefix('_').unwrap_or(&place.1).to_owned(),
            ..Relation::default()
        };
        result.push(relation_field(name.clone(), target, Arity::List, relation));
    }
    result
}

/// The data model `contract` describes, read from its storage plane, with names from its domain plane. Fails, with
/// the first problem, on a key over a column its table lacks.
pub(crate) fn resolve_contract(contract: &Value) -> Result<Schema, String> {
    let reader = Reader::new(contract);
    let (enums, enum_places) = enums(&reader);
    let joins = join_tables(&reader);
    let mut schema = Schema {
        provider: Some(if reader.target == "postgres" { "postgresql" } else { reader.target }.to_owned()),
        enums,
        models: vec![],
    };
    let mut places = BTreeMap::new();
    let mut by_model = BTreeMap::new();
    let mut drawn = Vec::new();
    for (namespace, name, table) in reader.tables() {
        let place = (namespace.clone(), name.clone());
        if joins.contains(&place) {
            continue;
        }
        let domain = reader.models.get(&place);
        let fields = entries(table.get("columns"))
            .map(|(column, value)| field(&reader, &enum_places, &place, domain.map(|(_, model)| *model), column, value))
            .collect();
        let model_name = domain.map_or(name.as_str(), |(model, _)| model);
        let mut model = Model {
            name: model_name.to_owned(),
            view: false,
            db_name: (model_name != name).then(|| name.clone()),
            namespace: reader.namespace(namespace),
            ignored: false,
            fields,
            indexes: vec![],
            span: SPAN,
            docs: vec![],
        };
        model.indexes = indexes(&model, table)?;
        if let Some((model_name, model_value)) = domain {
            let domain_namespace = reader
                .contract
                .pointer("/domain/namespaces")
                .and_then(Value::as_object)
                .and_then(|namespaces| namespaces.iter().find(|(_, n)| n.pointer(&format!("/models/{}", pointer(model_name))) == Some(model_value)))
                .map(|(namespace, _)| namespace.clone());
            if let Some(domain_namespace) = domain_namespace {
                by_model.insert((domain_namespace, (*model_name).to_owned()), schema.models.len());
            }
        }
        places.insert(place, schema.models.len());
        drawn.push((table, domain.map(|(_, model)| *model)));
        schema.models.push(model);
    }
    for (index, (table, model)) in drawn.into_iter().enumerate() {
        let mut relations = foreign_keys(&schema, &places, index, table, model)?;
        if let Some(model) = model {
            relations.extend(many_to_many(&joins, &by_model, model));
        }
        schema.models[index].fields.extend(relations);
    }
    Ok(schema)
}
