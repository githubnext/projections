//! CEL in rules files: what each expression may name, checked when the file
//! loads, and the functions every expression can call.
//!
//! Expressions see `item` (the entity or relationship judged), `from` and `to`
//! (a relationship's end entities), and in a `message`, `violation` (the
//! violation's keys). Every expression can call CEL's own functions,
//! `prose.code`, `prose.escape` and `prose.number`, `entity(id)`, which looks
//! up any entity (`null` for an unknown ID), `tables.<name>.row(entity)`, the
//! entity's row of a table as an optional value, and, in a file that names a
//! token estimator, `tokens(text)` and `tokens(text, family)`.

use super::model::{Expression, Table, TokenSettings};
use crate::check::known;
use crate::library;
use crate::value::{list, object, string, to_cel};
use cel::common::ast::{EntryExpr, Expr, IdedExpr};
use cel::objects::OptionalValue;
use cel::{Context, Env, Value as Cel};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

/// Namespaces of CEL's own qualified functions.
const CEL_NAMESPACES: [&str; 4] = ["math", "lists", "strings", "optional"];

pub fn environment() -> Arc<Env> {
    crate::rules::environment()
}

/// The dotted name an identifier chain spells, such as `tables.layers`.
fn qualified(expr: &IdedExpr) -> Option<String> {
    match &expr.expr {
        Expr::Ident(name) => Some(name.clone()),
        Expr::Select(select) if !select.test => qualified(&select.operand).map(|operand| format!("{operand}.{}", select.field)),
        _ => None,
    }
}

/// The library functions every rules expression can call.
const PROSE: [&str; 3] = ["prose.code", "prose.escape", "prose.number"];

/// What `tokens()` says when its file names no estimator: the version is never implicit.
const NO_ESTIMATOR: &str = "`tokens()` needs the rules file to name a token estimator, such as `tokens: {estimator: '1'}`; a version never changes, so its estimates don't either";

/// Checks what an expression names: every variable is one it can see, every
/// qualified function exists, and `tokens()` has an estimator (`tokens`).
pub fn check(expr: &IdedExpr, variables: &[&str], tables: &[Table], tokens: bool) -> Vec<String> {
    let mut problems = Vec::new();
    let mut bound = Vec::new();
    walk(expr, variables, tables, &mut bound, &mut problems);
    if !tokens && calls_tokens(expr) {
        problems.push(NO_ESTIMATOR.into());
    }
    problems.sort();
    problems.dedup();
    problems
}

fn walk(expr: &IdedExpr, variables: &[&str], tables: &[Table], bound: &mut Vec<String>, problems: &mut Vec<String>) {
    let visible = |name: &str, bound: &[String]| bound.iter().any(|known| known == name) || variables.contains(&name);
    match &expr.expr {
        Expr::Ident(name) => {
            if !visible(name, bound) {
                problems.push(match name.as_str() {
                    "prose" | "tables" => format!("`{name}` is a namespace of functions, not a value"),
                    _ => format!("Unknown variable `{name}`; this expression can see {}", seen(variables)),
                });
            }
        }
        Expr::Select(select) => walk(&select.operand, variables, tables, bound, problems),
        Expr::Call(call) => {
            let namespace = call
                .target
                .as_deref()
                .and_then(qualified)
                .filter(|name| !visible(name.split('.').next().unwrap_or_default(), bound));
            match namespace {
                Some(namespace) => {
                    let name = format!("{namespace}.{}", call.func_name);
                    if let Some(problem) = qualified_problem(&name, tables) {
                        problems.push(problem);
                    }
                }
                None => {
                    if let Some(target) = &call.target {
                        walk(target, variables, tables, bound, problems);
                    }
                    let ours = ["entity", "tokens"].contains(&call.func_name.as_str());
                    if call.target.is_none() && !ours && !known(&call.func_name) {
                        problems.push(format!("Unknown function `{}`", call.func_name));
                    }
                }
            }
            for arg in &call.args {
                walk(arg, variables, tables, bound, problems);
            }
        }
        Expr::Comprehension(comprehension) => {
            walk(&comprehension.iter_range, variables, tables, bound, problems);
            walk(&comprehension.accu_init, variables, tables, bound, problems);
            bound.push(comprehension.iter_var.clone());
            bound.push(comprehension.accu_var.clone());
            for child in [&comprehension.loop_cond, &comprehension.loop_step, &comprehension.result] {
                walk(child, variables, tables, bound, problems);
            }
            bound.truncate(bound.len() - 2);
        }
        Expr::List(items) => {
            for item in &items.elements {
                walk(item, variables, tables, bound, problems);
            }
        }
        Expr::Map(map) => {
            for entry in &map.entries {
                if let EntryExpr::MapEntry(entry) = &entry.expr {
                    walk(&entry.key, variables, tables, bound, problems);
                    walk(&entry.value, variables, tables, bound, problems);
                }
            }
        }
        Expr::Struct(_) => problems.push("Message construction is not supported".into()),
        _ => {}
    }
}

/// Whether an expression calls `tokens()` anywhere.
fn calls_tokens(expr: &IdedExpr) -> bool {
    match &expr.expr {
        Expr::Call(call) => {
            (call.target.is_none() && call.func_name == "tokens")
                || call.target.as_deref().is_some_and(calls_tokens)
                || call.args.iter().any(calls_tokens)
        }
        Expr::Select(select) => calls_tokens(&select.operand),
        Expr::Comprehension(c) => [&c.iter_range, &c.accu_init, &c.loop_cond, &c.loop_step, &c.result]
            .into_iter()
            .any(calls_tokens),
        Expr::List(items) => items.elements.iter().any(calls_tokens),
        Expr::Map(map) => map.entries.iter().any(|entry| match &entry.expr {
            EntryExpr::MapEntry(entry) => calls_tokens(&entry.key) || calls_tokens(&entry.value),
            _ => false,
        }),
        _ => false,
    }
}

fn seen(variables: &[&str]) -> String {
    if variables.is_empty() {
        "no variables".into()
    } else {
        variables.iter().map(|name| format!("`{name}`")).collect::<Vec<_>>().join(", ")
    }
}

fn qualified_problem(name: &str, tables: &[Table]) -> Option<String> {
    if PROSE.contains(&name) {
        return None;
    }
    if let Some(rest) = name.strip_prefix("tables.") {
        let Some((table, "row")) = rest.rsplit_once('.') else {
            return Some(format!(
                "Unknown function `{name}`; a table has one function, `tables.<name>.row(entity)`"
            ));
        };
        if tables.iter().any(|known| known.name == table) {
            return None;
        }
        let names: Vec<String> = tables.iter().map(|known| format!("`{}`", known.name)).collect();
        return Some(format!(
            "Unknown table `{table}`; the file declares {}",
            if names.is_empty() { "none".into() } else { names.join(", ") }
        ));
    }
    let namespace = name.split('.').next().unwrap_or_default();
    if CEL_NAMESPACES.contains(&namespace) && known(name) {
        return None;
    }
    Some(format!("Unknown function `{name}`"))
}

/// The root scope every expression of one evaluation runs in: the library,
/// `entity`, each table's `row` and, with the file's estimator, `tokens`.
pub fn root(
    env: Arc<Env>,
    entities: Arc<HashMap<String, Cel>>,
    tables: &[Table],
    key_values: Arc<TableKeys>,
    tokens: Option<TokenSettings>,
) -> Context<'static, 'static> {
    let mut scope = Context::with_env(env);
    if let Some(settings) = tokens {
        crate::eval::operator(&mut scope, "tokens", move |args| estimate_tokens(&settings, args));
    }
    for name in PROSE {
        let run = library::function(name)
            .and_then(|function| function.run)
            .expect("the library has prose");
        crate::eval::operator(&mut scope, name, run);
    }
    crate::eval::operator(&mut scope, "entity", move |args| match args {
        [Cel::String(id)] => Ok(entities.get(id.as_str()).cloned().unwrap_or(Cel::Null)),
        _ => Err("entity takes an ID".into()),
    });
    for (index, table) in tables.iter().enumerate() {
        let keys = key_values.clone();
        crate::eval::operator(&mut scope, leak(format!("tables.{}.row", table.name)), move |args| match args {
            [Cel::Map(map)] => {
                let id = map
                    .map
                    .get(&cel::objects::Key::String(Arc::new("id".into())))
                    .and_then(|id| match id {
                        Cel::String(id) => Some(id.as_str().to_owned()),
                        _ => None,
                    })
                    .ok_or("row takes an entity")?;
                Ok(match keys.row(index, &id) {
                    Some(row) => Cel::Opaque(Arc::new(OptionalValue::of(row))),
                    None => Cel::Opaque(Arc::new(OptionalValue::none())),
                })
            }
            _ => Err("row takes an entity".into()),
        });
    }
    scope
}

/// `tokens(text)` or `tokens(text, family)`: the text's estimated tokens with the file's estimator, for its family or
/// the one named.
fn estimate_tokens(settings: &TokenSettings, args: &[Cel]) -> Result<Cel, String> {
    let (text, family) = match args {
        [Cel::String(text)] => (text, settings.family.as_deref()),
        [Cel::String(text), Cel::String(family)] => (text, Some(family.as_str())),
        _ => return Err("tokens takes a string, and optionally a family's name".into()),
    };
    let estimate = projections_tokens::estimate(text, &settings.estimator, family).map_err(|error| error.to_string())?;
    i64::try_from(estimate.estimate)
        .map(Cel::Int)
        .map_err(|_| "too many tokens to count".into())
}

/// Function names live as long as the scope; a file has few tables.
fn leak(name: String) -> &'static str {
    Box::leak(name.into_boxed_str())
}

/// Each entity's row of each table, by entity ID, as CEL values.
#[derive(Default)]
pub struct TableKeys {
    rows: Vec<HashMap<String, Cel>>,
}

impl TableKeys {
    pub fn new(tables: &[Table], entities: &[Value]) -> TableKeys {
        let rows = tables
            .iter()
            .map(|table| {
                let mut rows = HashMap::new();
                for entity in entities {
                    let Some(key) = table.key.get(entity).and_then(Value::as_str) else {
                        continue;
                    };
                    let Some(row) = table.row(key) else { continue };
                    let mut fields: Vec<(String, Cel)> = vec![("key".into(), string(&row.key.text))];
                    for column in &table.columns {
                        let globs = row.columns.get(column).map(Vec::as_slice).unwrap_or_default();
                        fields.push((column.clone(), list(globs.iter().map(|glob| string(&glob.text)))));
                    }
                    rows.insert(entity["id"].as_str().unwrap_or_default().to_owned(), object(fields));
                }
                rows
            })
            .collect();
        TableKeys { rows }
    }

    fn row(&self, table: usize, id: &str) -> Option<Cel> {
        self.rows.get(table)?.get(id).cloned()
    }
}

/// Runs an expression in a child of `scope` with `variables` bound.
pub fn run(scope: &Context, variables: &[(&str, &Cel)], expression: &Expression) -> Result<Cel, String> {
    let mut child = scope.new_inner_scope();
    for (name, value) in variables {
        child.add_variable_from_value(*name, (*value).clone());
    }
    expression.program.execute(&child).map_err(|error| {
        let at = match expression.location.position {
            Some(position) => format!("line {}, column {}: ", position.line, position.column),
            None => String::new(),
        };
        format!("{at}`{}` failed: {error}", expression.source)
    })
}

/// A JSON value for CEL.
pub fn cel(value: &Value) -> Cel {
    to_cel(value)
}
