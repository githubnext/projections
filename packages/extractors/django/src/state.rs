//! The project state the migrations build, operation by operation, as
//! Django's own `state_forwards` builds it: each model's fields and options.

mod fields;
mod items;
mod models;

use crate::migrations::{App, Migration, path, read};
use crate::python::{Call, Expr, render};
use crate::swappable::model_label;
use anyhow::{Result, bail};
use std::collections::BTreeMap;
use std::rc::Rc;

/// An operation as a declaration reads it: its call (every name resolved through the migration's imports), the
/// migration and its app, where it is, and what the replay resolves names with.
#[derive(Clone)]
pub struct Op<'a> {
    /// The app label of the migration it is in.
    pub app: &'a str,
    /// The operation's class name for one of Django's, else its dotted path.
    pub kind: &'a str,
    /// The call that makes the operation: its arguments and line.
    pub call: &'a Call,
    /// Where it is: the migration file and the call's line.
    pub origin: Origin,
    /// The model a swappable setting (`AUTH_USER_MODEL`) names.
    pub swappable: &'a dyn Fn(&str) -> Option<String>,
    /// The migration it is in.
    pub migration: &'a Migration,
    /// The operations the replay reads with, for the operations this one stands for.
    pub operations: &'a Operations,
}

impl Op<'_> {
    /// Replays `expr`, an operation this one holds or stands for (`SeparateDatabaseAndState`'s), as part of the same
    /// migration.
    pub fn apply(&self, state: &mut State, expr: &Expr) {
        state.operation(self.migration, expr, self.swappable, self.operations);
    }

    /// Replays the Django operations `python` (a list's items, as a migration writes them, with `migrations` and
    /// `models` imported from `django.db`) at this operation's line: what a project's own operation stands for. Python
    /// that isn't a list of operations fails.
    pub fn expand(&self, state: &mut State, python: &str) -> Result<()> {
        let source = format!(
            "from django.db import migrations, models\n\nclass Migration(migrations.Migration):\n    operations = [\n{python}\n    ]\n"
        );
        let app = App {
            label: self.app.to_owned(),
            directory: self.app.to_owned(),
        };
        let mut notes = Vec::new();
        let Some(expanded) = read(&app, &self.migration.name, &self.origin.path, &source, self.swappable, &mut notes)? else {
            bail!("{}:{}: {} expands to no operations", self.origin.path, self.origin.line, self.kind);
        };
        if let Some(reason) = expanded.unresolved {
            bail!(
                "{}:{}: {} expands to operations that can't be read: {reason}",
                self.origin.path,
                self.origin.line,
                self.kind
            );
        }
        for expr in &expanded.operations {
            self.apply(state, &at_line(expr, self.origin.line));
        }
        Ok(())
    }
}

/// `expr` with every call in it at `line`: what an operation stands for is where the operation is.
fn at_line(expr: &Expr, line: usize) -> Expr {
    let all = |items: &[Expr]| items.iter().map(|item| at_line(item, line)).collect();
    match expr {
        Expr::Call(call) => Expr::Call(Call {
            function: Box::new(at_line(&call.function, line)),
            args: all(&call.args),
            kwargs: call.kwargs.iter().map(|(key, value)| (key.clone(), at_line(value, line))).collect(),
            line,
        }),
        Expr::List(items) => Expr::List(all(items)),
        Expr::Tuple(items) => Expr::Tuple(all(items)),
        Expr::Set(items) => Expr::Set(all(items)),
        Expr::Dict(pairs) => Expr::Dict(
            pairs
                .iter()
                .map(|(key, value)| (at_line(key, line), at_line(value, line)))
                .collect(),
        ),
        Expr::Starred(inner) => Expr::Starred(Box::new(at_line(inner, line))),
        other => other.clone(),
    }
}

/// How a declaration replays an operation into the state.
type Replay = dyn Fn(&mut State, &Op<'_>) -> Result<()>;

/// What one operation does to the state.
#[derive(Clone)]
pub struct Operation {
    replay: Rc<Replay>,
}

impl Operation {
    /// An operation replayed by `replay`. An error fails the extraction.
    pub fn new(replay: impl Fn(&mut State, &Op<'_>) -> Result<()> + 'static) -> Self {
        Operation { replay: Rc::new(replay) }
    }

    /// One of the state's own replays, which can't fail.
    fn of(replay: fn(&mut State, &Op<'_>)) -> Self {
        Operation::new(move |state, op| {
            replay(state, op);
            Ok(())
        })
    }
}

/// The operations a migration's calls are replayed with: Django's by their class names, a project's own or another
/// library's by their dotted paths (`shop.migrations.operations.CreateAuditTrigger`). One it lacks is listed in
/// `metadata.opaque`.
#[derive(Clone, Default)]
pub struct Operations {
    operations: BTreeMap<String, Operation>,
}

impl Operations {
    /// Django's operations and its PostgreSQL extensions', as `state_forwards` applies them.
    pub fn django() -> Self {
        let mut operations = Operations::default();
        let ignored = Operation::of(|_, _| {});
        let table: [(&[&str], Operation); 17] = [
            (&["CreateModel"], Operation::of(State::create_model)),
            (&["DeleteModel"], Operation::of(State::delete_model)),
            (&["RenameModel"], Operation::of(State::rename_model)),
            (&["AlterModelTable"], Operation::of(State::alter_table)),
            (&["AlterModelTableComment"], Operation::of(State::alter_table_comment)),
            (&["AlterModelOptions"], Operation::of(State::alter_options)),
            (&["AlterUniqueTogether", "AlterIndexTogether"], Operation::of(State::alter_together)),
            (&["AlterOrderWithRespectTo"], Operation::of(State::alter_order)),
            (&["AddField", "AlterField"], Operation::of(State::add_field)),
            (&["RemoveField"], Operation::of(State::remove_field)),
            (&["RenameField"], Operation::of(State::rename_field)),
            (
                &[
                    "AddIndex",
                    "AddIndexConcurrently",
                    "AddConstraint",
                    "AddConstraintNotValid",
                    "AlterConstraint",
                ],
                Operation::of(State::add_item),
            ),
            (
                &["RemoveIndex", "RemoveIndexConcurrently", "RemoveConstraint"],
                Operation::of(State::remove_item),
            ),
            (&["RenameIndex"], Operation::of(State::rename_index)),
            (&["CreateExtension"], Operation::of(State::create_extension)),
            (
                &[
                    "BloomExtension",
                    "BtreeGinExtension",
                    "BtreeGistExtension",
                    "CITextExtension",
                    "CryptoExtension",
                    "HStoreExtension",
                    "TrigramExtension",
                    "UnaccentExtension",
                ],
                Operation::of(State::named_extension),
            ),
            // Options of the ORM, not the schema, and operations that change no table.
            (
                &["AlterModelManagers", "ValidateConstraint", "CreateCollation", "RemoveCollation"],
                ignored,
            ),
        ];
        for (names, operation) in table {
            for name in names {
                operations.define(name, operation.clone());
            }
        }
        operations.define("SeparateDatabaseAndState", Operation::of(State::separate));
        operations.define("RunSQL", Operation::of(State::run_sql));
        operations.define("RunPython", Operation::of(State::run_python));
        operations
    }

    /// Defines the operation `name` (a Django class name, or a dotted path), replacing any it had.
    pub fn define(&mut self, name: &str, operation: Operation) -> &mut Self {
        self.operations.insert(name.to_owned(), operation);
        self
    }

    /// Removes the operation `name`, so its uses are listed in `metadata.opaque`.
    pub fn remove(&mut self, name: &str) -> &mut Self {
        self.operations.remove(name);
        self
    }

    /// The operation `name`, if it has one.
    pub fn get(&self, name: &str) -> Option<&Operation> {
        self.operations.get(name)
    }

    /// The names of its operations, in byte order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.operations.keys().map(String::as_str)
    }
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
    /// What wasn't replayed: SQL, Python code, operations the replay doesn't know.
    pub opaque: Vec<Opaque>,
    /// The database extensions migrations create, each with where.
    pub extensions: Vec<(String, Origin)>,
    /// Operations that name a model or field the state doesn't have.
    pub notes: Vec<String>,
    /// The first error a project's operation replayed, which fails the migration's replay.
    failure: Option<anyhow::Error>,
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

    /// Lists `detail` of `kind` at `origin` in `metadata.opaque`: what the replay doesn't interpret.
    pub fn opaque(&mut self, kind: &str, detail: String, origin: Origin) {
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

    /// Applies every operation of `migration`, each with the operation of its name in `operations`.
    pub fn apply(&mut self, migration: &Migration, swappable: &dyn Fn(&str) -> Option<String>, operations: &Operations) -> Result<()> {
        if let Some(reason) = &migration.unresolved {
            let origin = Origin {
                path: migration.path.clone(),
                line: migration.line,
            };
            self.opaque("operations", reason.clone(), origin);
        }
        self.failure = None;
        for operation in &migration.operations {
            self.operation(migration, operation, swappable, operations);
        }
        match self.failure.take() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    /// Replays one operation of `migration`. An operation `operations` lacks is listed in `metadata.opaque`.
    pub fn operation(&mut self, migration: &Migration, expr: &Expr, swappable: &dyn Fn(&str) -> Option<String>, operations: &Operations) {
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
        // Django's operations by their class name, when the call is Django's; any other by its dotted path, so a
        // migration's own class that shares a name with one of Django's (`AddField`) is never replayed as Django's.
        let kind = operation(call).or_else(|| path(&call.function).filter(|path| path.contains('.')));
        let Some((kind, replay)) = kind.and_then(|kind| operations.get(kind).map(|replay| (kind, replay.clone()))) else {
            self.opaque("operation", render(&call.function), origin);
            return;
        };
        let op = Op {
            app: migration.app.as_str(),
            kind,
            call,
            origin,
            swappable,
            migration,
            operations,
        };
        if let Err(error) = (replay.replay)(self, &op)
            && self.failure.is_none()
        {
            self.failure = Some(error);
        }
    }

    /// `SeparateDatabaseAndState`: its state operations, as the state sees them.
    pub fn separate(&mut self, op: &Op) {
        for operation in op.call.arg(1, "state_operations").and_then(Expr::items).unwrap_or_default() {
            op.apply(self, operation);
        }
    }

    /// `RunSQL`: its SQL, listed in `metadata.opaque`, and the state operations it declares.
    pub fn run_sql(&mut self, op: &Op) {
        let sql = op.call.arg(0, "sql").map(|sql| match sql {
            Expr::Str(text) => text.trim().to_owned(),
            other => render(other),
        });
        self.opaque("RunSQL", sql.unwrap_or_default(), op.origin.clone());
        for operation in op.call.kwarg("state_operations").and_then(Expr::items).unwrap_or_default() {
            op.apply(self, operation);
        }
    }

    /// `RunPython`: its code, listed in `metadata.opaque`.
    pub fn run_python(&mut self, op: &Op) {
        let code = op.call.arg(0, "code").map(render).unwrap_or_default();
        self.opaque("RunPython", code, op.origin.clone());
    }
}
