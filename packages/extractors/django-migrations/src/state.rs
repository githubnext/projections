//! The project state the migrations build, operation by operation, as
//! Django's own `state_forwards` builds it: each model's fields and options.

mod fields;
mod items;
mod models;

use crate::migrations::{Migration, path};
use crate::python::{Call, Expr, render};
use crate::swappable::model_label;
use std::collections::BTreeMap;

/// An operation's call, its migration's app and where it is.
struct Op<'a> {
    app: &'a str,
    kind: &'a str,
    call: &'a Call,
    origin: Origin,
    swappable: &'a dyn Fn(&str) -> Option<String>,
}

/// The field a value declares, when it is a field's call.
fn field_of(value: Option<&Expr>, origin: &Origin) -> Option<Field> {
    match value {
        Some(Expr::Call(call)) => Some(Field {
            call: call.clone(),
            origin: Origin {
                path: origin.path.clone(),
                line: call.line,
            },
        }),
        _ => None,
    }
}

/// Where something was declared: a migration file and line.
#[derive(Clone, Debug, PartialEq)]
pub struct Origin {
    pub path: String,
    pub line: usize,
}

/// A field: the call that declares it (its class and arguments, every name resolved), and where.
#[derive(Clone, Debug)]
pub struct Field {
    pub call: Call,
    pub origin: Origin,
}

impl Field {
    /// The class path the field's call names.
    pub fn class(&self) -> String {
        path(&self.call.function).map_or_else(|| render(&self.call.function), str::to_owned)
    }
}

/// An index or constraint: its declaring call and where.
#[derive(Clone, Debug)]
pub struct Item {
    pub call: Call,
    pub origin: Origin,
}

impl Item {
    pub fn name(&self) -> Option<&str> {
        self.call.kwarg("name").and_then(Expr::as_str)
    }

    /// The field names its `fields` lists, descending ones with a leading `-`.
    pub fn fields(&self) -> Vec<String> {
        strings(self.call.kwarg("fields"))
    }
}

fn strings(value: Option<&Expr>) -> Vec<String> {
    value
        .and_then(Expr::items)
        .unwrap_or_default()
        .iter()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
}

#[derive(Clone, Debug)]
pub struct Model {
    pub app: String,
    pub name: String,
    pub fields: Vec<(String, Field)>,
    pub db_table: Option<String>,
    pub comment: Option<Expr>,
    pub tablespace: Option<String>,
    pub managed: bool,
    pub proxy: bool,
    pub swappable: Option<String>,
    pub order_with_respect_to: Option<String>,
    pub unique_together: Vec<(Vec<String>, Origin)>,
    pub index_together: Vec<(Vec<String>, Origin)>,
    pub indexes: Vec<Item>,
    pub constraints: Vec<Item>,
    pub origin: Origin,
}

impl Model {
    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|(n, _)| n == name).map(|(_, field)| field)
    }

    /// The model's table: its `db_table`, or Django's `<app>_<model>`.
    pub fn table(&self) -> String {
        self.db_table
            .clone()
            .unwrap_or_else(|| format!("{}_{}", self.app, self.name.to_lowercase()))
    }
}

/// Content a static reading can't interpret: SQL, Python code, a custom
/// operation or field class.
#[derive(Clone, Debug)]
pub struct Opaque {
    pub kind: String,
    pub detail: String,
    pub origin: Origin,
}

#[derive(Default)]
pub struct State {
    /// Models by app label and lowercased name.
    pub models: BTreeMap<(String, String), Model>,
    pub opaque: Vec<Opaque>,
    pub extensions: Vec<(String, Origin)>,
    /// Operations that name a model or field the state doesn't have.
    pub notes: Vec<String>,
}

/// A model reference (`"shop.Product"`, `"Product"`, `"self"`) as `(app, lowercased model)`.
pub fn reference(value: &Expr, app: &str, model: &str, swappable: &dyn Fn(&str) -> Option<String>) -> Option<(String, String)> {
    let label = model_label(value, swappable)?;
    if label == "self" {
        return Some((app.to_owned(), model.to_lowercase()));
    }
    Some(match label.split_once('.') {
        Some((app, model)) => (app.to_owned(), model.to_lowercase()),
        None => (app.to_owned(), label.to_lowercase()),
    })
}

fn together(value: Option<&Expr>) -> Vec<Vec<String>> {
    let Some(items) = value.and_then(Expr::items) else {
        return Vec::new();
    };
    // A single group may be written without its enclosing tuple.
    if items.iter().all(|item| item.as_str().is_some()) {
        return if items.is_empty() { Vec::new() } else { vec![strings(value)] };
    }
    items.iter().map(|group| strings(Some(group))).collect()
}

fn calls(value: Option<&Expr>) -> Vec<Call> {
    value
        .and_then(Expr::items)
        .unwrap_or_default()
        .iter()
        .filter_map(|item| match item {
            Expr::Call(call) => Some(call.clone()),
            _ => None,
        })
        .collect()
}

fn text(value: Option<&Expr>) -> Option<String> {
    value.and_then(Expr::as_str).map(str::to_owned)
}

/// The operation a call makes: its class name, when Django or its
/// PostgreSQL extensions define it.
fn operation(call: &Call) -> Option<&str> {
    let path = path(&call.function)?;
    let (module, name) = path.rsplit_once('.')?;
    match module {
        "django.db.migrations" | "django.db.migrations.operations" => Some(name),
        _ if module.starts_with("django.db.migrations.operations.") => Some(name),
        "django.contrib.postgres.operations" => Some(name),
        _ => None,
    }
}

impl State {
    fn origin(migration: &Migration, call: &Call) -> Origin {
        Origin {
            path: migration.path.clone(),
            line: call.line,
        }
    }

    fn opaque(&mut self, kind: &str, detail: String, origin: Origin) {
        self.opaque.push(Opaque {
            kind: kind.to_owned(),
            detail,
            origin,
        });
    }

    fn model(&mut self, app: &str, name: Option<&Expr>, origin: &Origin, operation: &str) -> Option<&mut Model> {
        let name = name?.as_str()?.to_lowercase();
        let key = (app.to_owned(), name.clone());
        if !self.models.contains_key(&key) {
            self.notes.push(format!(
                "{}:{}: {operation} names {app}.{name}, which no earlier migration creates",
                origin.path, origin.line
            ));
        }
        self.models.get_mut(&key)
    }

    /// Applies every operation of `migration`.
    pub fn apply(&mut self, migration: &Migration, swappable: &dyn Fn(&str) -> Option<String>) {
        if let Some(reason) = &migration.unresolved {
            let origin = Origin {
                path: migration.path.clone(),
                line: migration.line,
            };
            self.opaque("operations", reason.clone(), origin);
        }
        for operation in &migration.operations {
            self.operation(migration, operation, swappable);
        }
    }

    fn operation(&mut self, migration: &Migration, expr: &Expr, swappable: &dyn Fn(&str) -> Option<String>) {
        let Expr::Call(call) = expr else {
            // A name or expression: an operation built elsewhere in the module.
            let origin = Origin {
                path: migration.path.clone(),
                line: migration.line,
            };
            self.opaque("operation", render(expr), origin);
            return;
        };
        let origin = Self::origin(migration, call);
        let app = migration.app.as_str();
        let Some(kind) = operation(call) else {
            self.opaque("operation", render(&call.function), origin);
            return;
        };
        let op = Op {
            app,
            kind,
            call,
            origin: origin.clone(),
            swappable,
        };
        match kind {
            "CreateModel" => self.create_model(op),
            "DeleteModel" => self.delete_model(op),
            "RenameModel" => self.rename_model(op),
            "AlterModelTable" => self.alter_table(op),
            "AlterModelTableComment" => self.alter_table_comment(op),
            "AlterModelOptions" => self.alter_options(op),
            "AlterUniqueTogether" | "AlterIndexTogether" => self.alter_together(op),
            "AlterOrderWithRespectTo" => self.alter_order(op),
            "AddField" | "AlterField" => self.add_field(op),
            "RemoveField" => self.remove_field(op),
            "RenameField" => self.rename_field(op),
            "AddIndex" | "AddIndexConcurrently" | "AddConstraint" | "AddConstraintNotValid" | "AlterConstraint" => self.add_item(op),
            "RemoveIndex" | "RemoveIndexConcurrently" | "RemoveConstraint" => self.remove_item(op),
            "RenameIndex" => self.rename_index(op),
            "CreateExtension" => self.create_extension(op),
            "BloomExtension" | "BtreeGinExtension" | "BtreeGistExtension" | "CITextExtension" | "CryptoExtension" | "HStoreExtension"
            | "TrigramExtension" | "UnaccentExtension" => self.named_extension(op),
            "SeparateDatabaseAndState" => {
                for operation in call.arg(1, "state_operations").and_then(Expr::items).unwrap_or_default() {
                    self.operation(migration, operation, swappable);
                }
            }
            "RunSQL" => {
                let sql = call.arg(0, "sql").map(|sql| match sql {
                    Expr::Str(text) => text.trim().to_owned(),
                    other => render(other),
                });
                self.opaque("RunSQL", sql.unwrap_or_default(), origin);
                for operation in call.kwarg("state_operations").and_then(Expr::items).unwrap_or_default() {
                    self.operation(migration, operation, swappable);
                }
            }
            "RunPython" => {
                let code = call.arg(0, "code").map(render).unwrap_or_default();
                self.opaque("RunPython", code, origin);
            }
            // Options of the ORM, not the schema, and operations that change no table.
            "AlterModelManagers" | "ValidateConstraint" | "CreateCollation" | "RemoveCollation" => {}
            _ => self.opaque("operation", render(&call.function), origin),
        }
    }
}
