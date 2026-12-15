//! `for` loops over literal lists, and the strings their variables give routes and scopes.

use super::Scope;
use projections_extractor_elixir_support::{Arg, Expr, Kind};

/// A `for` over a literal list with no filters (`for prefix <- ["/", "/repos/:repository"]`): its variable and the
/// values it takes, as strings (an atom's name for an atom).
pub(super) fn literal_loop(args: &[Arg]) -> Option<(String, Vec<String>)> {
    let [Arg::Positional(generator)] = args else {
        return None;
    };
    let Kind::Binary { op, left, right } = &generator.kind else {
        return None;
    };
    let Kind::Var(variable) = &left.kind else {
        return None;
    };
    if op != "<-" {
        return None;
    }
    let values = match right.list() {
        Some(items) => items
            .iter()
            .map(|item| match item {
                Arg::Positional(expr) => expr.string().or(expr.atom()).map(str::to_owned),
                Arg::Pair(..) => None,
            })
            .collect::<Option<Vec<_>>>()?,
        None => right.atoms()?,
    };
    Some((variable.clone(), values))
}

impl Scope {
    /// A string a route or scope gives: a literal, a variable a literal loop binds, or a string interpolating only
    /// such variables; `None` when it is computed otherwise.
    pub(super) fn text(&self, expr: &Expr) -> Option<String> {
        if let Some(text) = expr.string() {
            return Some(text.to_owned());
        }
        let bound = |name: &str| {
            self.bindings
                .iter()
                .rev()
                .find(|(variable, _)| variable == name)
                .map(|(_, value)| value.clone())
        };
        match &expr.kind {
            Kind::Var(name) => bound(name),
            Kind::Str { value, interpolated: true } => {
                let mut out = String::new();
                let mut rest = value.as_str();
                while let Some(start) = rest.find("#{") {
                    out.push_str(&rest[..start]);
                    let end = rest[start..].find('}')? + start;
                    out.push_str(&bound(rest[start + 2..end].trim())?);
                    rest = &rest[end + 1..];
                }
                out.push_str(rest);
                Some(out)
            }
            _ => None,
        }
    }
}
