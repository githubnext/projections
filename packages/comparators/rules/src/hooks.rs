//! Hooks: CEL expressions an extractor evaluates over one item at a time, the second tier of a built-in's
//! conventions (`docs/design/proposals/extractor-sdks.md`). A hook is checked against the declared types of what it can see when
//! the definition that holds it loads, and evaluated under the same deterministic cost meter as rules files.
//!
//! Extractors link this crate natively: the same interpreter, standard library, checker and cost meter as rules files
//! and `rules.wasm`, with nothing else. A hook can't read files, run programs or reach the network, because nothing it
//! can call does: its environment is CEL's own functions, the pure functions of the standard library ([`LIBRARY`]) and
//! the helpers its extractor declares, which see only their arguments. So hooks, like rules files, need no trust.
//!
//! [`LIBRARY`]: crate::library::LIBRARY

use crate::check::Checker;
pub use crate::check::Scope;
use crate::children::children;
use crate::cost;
pub use crate::cost::{DEFAULT_BUDGET, Meter};
use crate::eval::{Vars, operator, run};
use crate::library::LIBRARY;
use crate::rules::{Expression, environment};
pub use crate::types::Ty;
pub use crate::types::{list, map};
use crate::value::{to_cel, to_json};
use cel::common::ast::{Expr, IdedExpr};
use cel::objects::Key;
use cel::{Context, Env, Value as Cel};
use projections_engine::fail;
pub use projections_engine::{Diagnostic, Failure};
use serde_json::Value;
use std::sync::Arc;

/// The diagnostic code of a hook that doesn't load: it doesn't parse, or names something it can't see, or has the
/// wrong type.
pub const INVALID: &str = "invalid-hook";
/// The diagnostic code of a hook that fails when it runs, or exceeds its cost budget.
pub const EVALUATION: &str = "hook-evaluation";

type Run = dyn Fn(&[Value]) -> Result<Value, String> + Send + Sync;

/// A function an extractor's hooks can call besides CEL's and the standard library's: given its arguments as JSON,
/// what it returns. It sees only its arguments.
#[derive(Clone)]
struct Helper {
    name: &'static str,
    params: Vec<Ty>,
    returns: Ty,
    run: Arc<Run>,
}

/// What an extractor's hooks can call: CEL's functions, the standard library's pure functions, and its own helpers.
pub struct Environment {
    env: Arc<Env>,
    helpers: Arc<Vec<Helper>>,
}

impl Default for Environment {
    fn default() -> Self {
        Environment {
            env: environment(),
            helpers: Arc::new(Vec::new()),
        }
    }
}

impl Environment {
    pub fn new() -> Self {
        Environment::default()
    }

    /// This environment with a helper named `name`, which takes `params` and returns `returns`: `run` given its
    /// arguments as JSON, which must have the type it declares. Its name must be an identifier that no CEL or library
    /// function has. Hooks this environment compiled before keep the helpers it had then.
    pub fn helper(
        mut self,
        name: &'static str,
        params: Vec<Ty>,
        returns: Ty,
        run: impl Fn(&[Value]) -> Result<Value, String> + Send + Sync + 'static,
    ) -> Self {
        assert!(
            !crate::check::known(name)
                && crate::library::function(name).is_none()
                && !crate::macros::MACROS.contains(&name)
                && !name.contains('.'),
            "a hook helper's name is an identifier no CEL function, library function or macro has: `{name}`"
        );
        Arc::make_mut(&mut self.helpers).push(Helper {
            name,
            params,
            returns,
            run: Arc::new(run),
        });
        self
    }

    /// Compiles the hook `source`, written at `path` (for messages), and checks it in each of `scopes`: the variables
    /// it sees for each kind of item it runs on, by that kind's name. It must return `returns` or null; with `dyn`, any
    /// value that has a JSON form. Every problem is an [`INVALID`] diagnostic at `path`; one that only some of the
    /// scopes have names them, and a hook checked in none doesn't load.
    pub fn compile(&self, source: &str, path: &str, scopes: &[(&str, Scope)], returns: &Ty) -> Result<Hook, Failure> {
        if scopes.is_empty() {
            return Err(fail(INVALID, path, "This hook runs on no kind of item, so nothing can check it"));
        }
        let expression = crate::rules::expression(source, path, &self.env).map_err(|failure| retag(failure, INVALID))?;
        let mut found: Vec<(String, Vec<&str>)> = Vec::new();
        let mut unreachable = Vec::new();
        comparison_only(&expression.parsed, &mut unreachable);
        for name in unreachable {
            found.push((
                format!("`{name}` reads a comparison, which a hook doesn't have"),
                scopes.iter().map(|(kind, _)| *kind).collect(),
            ));
        }
        for (kind, scope) in scopes {
            let mut checker = Checker::with_natives(
                self.helpers
                    .iter()
                    .map(|helper| (helper.name, helper.params.as_slice(), &helper.returns)),
            );
            let ty = checker.check(&expression, scope);
            let (mut diagnostics, _) = checker.into_diagnostics();
            if let Some(problem) = result_problem(&ty, returns) {
                diagnostics.push(expression.at(INVALID, expression.parsed.id, &problem));
            }
            for diagnostic in diagnostics {
                match found.iter_mut().find(|(message, _)| *message == diagnostic.message) {
                    Some((_, kinds)) if kinds.contains(kind) => {}
                    Some((_, kinds)) => kinds.push(kind),
                    None => found.push((diagnostic.message, vec![kind])),
                }
            }
        }
        if found.is_empty() {
            return Ok(Hook {
                expression,
                env: self.env.clone(),
                helpers: self.helpers.clone(),
            });
        }
        Err(found
            .into_iter()
            .map(|(message, kinds)| {
                let message = if kinds.len() == scopes.len() {
                    message
                } else {
                    format!("For {}: {message}", kinds.join(" and "))
                };
                Diagnostic::new(INVALID, path, &message)
            })
            .collect())
    }
}

/// The library functions `expr` calls that read a comparison (`graph.*`, `generated.only`), which hooks don't
/// register: only the pure ones, which see nothing but their arguments.
fn comparison_only(expr: &IdedExpr, out: &mut Vec<String>) {
    if let Expr::Call(call) = &expr.expr {
        let name = match call.target.as_deref().map(|target| &target.expr) {
            Some(Expr::Ident(namespace)) => format!("{namespace}.{}", call.func_name),
            _ => call.func_name.clone(),
        };
        if crate::library::function(&name).is_some_and(|function| function.run.is_none()) && !out.contains(&name) {
            out.push(name);
        }
    }
    children(expr).for_each(|child| comparison_only(child, out));
}

/// What's wrong with a hook whose result is `ty` where `returns` (or null) is expected, if anything certainly is.
fn result_problem(ty: &Ty, returns: &Ty) -> Option<String> {
    if let Some(part) = jsonless(ty) {
        let whole = ty.to_string();
        return Some(if part == whole {
            format!("A hook returns a value with a JSON form, not {whole}")
        } else {
            format!("A hook returns a value with a JSON form, not {whole}: its {part} have none")
        });
    }
    if *returns != Ty::Dyn && !crate::types::assignable(ty, returns) {
        return Some(format!("This hook returns {ty}, not {returns} or null"));
    }
    None
}

/// The part of a value of type `ty` that certainly has no JSON form: bytes, a type, an optional, or a map key that
/// isn't a string, at any depth.
fn jsonless(ty: &Ty) -> Option<String> {
    match ty {
        Ty::Bytes | Ty::Type | Ty::Optional(_) => Some(ty.to_string()),
        Ty::List(item) => jsonless(item),
        Ty::Map(key, _) if !matches!(**key, Ty::String | Ty::Dyn | Ty::Never) => Some(format!("{key} keys")),
        Ty::Map(_, value) => jsonless(value),
        Ty::Record(fields) => fields.values().find_map(jsonless),
        _ => None,
    }
}

/// Whether `value`, as a hook reads it, has the type `ty`: a JSON number is an int when it is a whole one that fits,
/// and a double otherwise, so no helper's value is a uint, bytes, a type or an optional.
fn conforms(value: &Value, ty: &Ty) -> bool {
    match (ty, value) {
        (Ty::Dyn, _) => true,
        (Ty::Null, Value::Null) | (Ty::Bool, Value::Bool(_)) | (Ty::String, Value::String(_)) => true,
        (Ty::Int, Value::Number(number)) => number.is_i64(),
        (Ty::Double, Value::Number(number)) => !number.is_i64(),
        (Ty::List(item), Value::Array(items)) => items.iter().all(|value| conforms(value, item)),
        (Ty::Map(key, item), Value::Object(fields)) => {
            matches!(**key, Ty::String | Ty::Dyn) && fields.values().all(|value| conforms(value, item))
        }
        (Ty::Record(declared), Value::Object(fields)) => {
            declared.len() == fields.len()
                && declared
                    .iter()
                    .all(|(name, ty)| fields.get(name).is_some_and(|value| conforms(value, ty)))
        }
        (Ty::Object(name), Value::Object(fields)) => crate::types::fields(name).is_some_and(|declared| {
            fields.iter().all(|(field, value)| {
                declared
                    .iter()
                    .find(|(name, _)| *name == field.as_str())
                    .is_some_and(|(_, ty)| conforms(value, ty))
            })
        }),
        _ => false,
    }
}

/// What kind of value a hook reads `value` as, for messages.
fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "a bool",
        Value::Number(number) if number.is_i64() => "an int",
        Value::Number(_) => "a double",
        Value::String(_) => "a string",
        Value::Array(_) => "a list",
        Value::Object(_) => "a map",
    }
}

/// Charges `meter` what copying `values` costs, one unit per value and per byte of its strings and map keys, before
/// anything copies them. It stops as soon as they are past the budget, and charges what it counted then too, so every
/// later charge on the meter fails as well: whether copying them fits.
fn within<'v>(values: impl IntoIterator<Item = &'v Cel>, meter: &Meter) -> bool {
    let units = size(values, meter.remaining());
    meter.charge(units).is_ok()
}

/// What copying `values` costs, counted until it is past `limit`: their size, or more than `limit`.
fn size<'v>(values: impl IntoIterator<Item = &'v Cel>, limit: u64) -> u64 {
    let mut pending: Vec<&Cel> = values.into_iter().collect();
    let mut units: u64 = 0;
    while let Some(value) = pending.pop() {
        units = units.saturating_add(1);
        match value {
            Cel::String(text) => units = units.saturating_add(text.len() as u64),
            Cel::List(items) => pending.extend(items.iter()),
            Cel::Map(map) => {
                for (key, item) in map.map.iter() {
                    if let Key::String(key) = key {
                        units = units.saturating_add(key.len() as u64);
                    }
                    pending.push(item);
                }
            }
            _ => {}
        }
        if units > limit {
            break;
        }
    }
    units
}

/// What a function a hook calls costs before it runs: copying its arguments, which the library's functions and the
/// extractor's helpers may do (`json` writes its argument out whole), so a large value named many times fails the
/// budget before it is copied.
fn charged(meter: &Arc<Meter>, args: &[Cel]) -> Result<(), String> {
    if within(args, meter) {
        Ok(())
    } else {
        Err("The hook exceeded its cost budget".into())
    }
}

fn retag(failure: Failure, code: &str) -> Failure {
    failure
        .into_iter()
        .map(|diagnostic| Diagnostic::new(code, &diagnostic.path, &diagnostic.message))
        .collect()
}

/// A compiled, checked hook.
pub struct Hook {
    expression: Expression,
    env: Arc<Env>,
    helpers: Arc<Vec<Helper>>,
}

impl Hook {
    /// The hook as written.
    pub fn source(&self) -> &str {
        &self.expression.source
    }

    /// Where it is written, which its failures name: the path it was compiled at.
    pub fn path(&self) -> &str {
        &self.expression.location.path
    }

    /// The hook's value with `variables` bound, charged to `meter`, which an extraction's hooks share. A value without a
    /// JSON form, a failure while it runs, or a meter past its budget, here or before, is an [`EVALUATION`] failure
    /// that names the hook.
    pub fn evaluate(&self, variables: &[(&str, &Value)], meter: &Arc<Meter>) -> Result<Value, Failure> {
        let fail_with = |message: &str| {
            fail(
                EVALUATION,
                &self.expression.location.path,
                &format!("{message} (in `{}`)", self.source()),
            )
        };
        if meter.exceeded() {
            return Err(fail_with("The hook exceeded its cost budget"));
        }
        let vars = Vars::new(variables.iter().map(|(name, value)| (*name, to_cel(value))));
        let mut root = Context::with_env(self.env.clone());
        root.set_variable_resolver(&vars);
        for function in LIBRARY {
            if let Some(run) = function.run {
                let meter = meter.clone();
                operator(&mut root, function.name, move |args: &[Cel]| {
                    charged(&meter, args)?;
                    run(args)
                });
            }
        }
        for helper in self.helpers.iter() {
            let (name, run, returns, meter) = (helper.name, helper.run.clone(), helper.returns.clone(), meter.clone());
            operator(&mut root, name, move |args: &[Cel]| {
                charged(&meter, args)?;
                let args = args.iter().map(to_json).collect::<Result<Vec<_>, _>>()?;
                let value = run(&args)?;
                // The checker trusted the type the helper declares: hold it to that.
                if !conforms(&value, &returns) {
                    return Err(format!("The helper `{name}` returned {}, not {returns}", kind(&value)));
                }
                Ok(to_cel(&value))
            });
        }
        cost::register(&mut root, meter.clone());
        match run(&root, &self.expression) {
            Err(_) if meter.exceeded() => Err(fail_with("The hook exceeded its cost budget")),
            Err(failure) => Err(retag(failure, EVALUATION)),
            Ok(value) => {
                // Building the result copies nothing, but converting it does: an expression can name one large value
                // many times. Charge its size first, so a large result fails its budget rather than the process.
                if !within([&value], meter) {
                    return Err(fail_with("The hook exceeded its cost budget"));
                }
                to_json(&value).map_err(|message| fail_with(&message))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::size;
    use cel::Value as Cel;
    use std::sync::Arc;

    #[test]
    fn sizing_a_value_stops_past_its_limit() {
        let item = Cel::String(Arc::new("x".repeat(9)));
        let list = Cel::List(Arc::new(vec![item; 100]));
        assert_eq!(size([&list], u64::MAX), 1 + 100 * 10);
        // Past the limit after the first item, so it counts no further.
        assert_eq!(size([&list], 5), 11);
        // At the limit isn't past it.
        assert_eq!(size([&list], 11), 21);
    }
}
