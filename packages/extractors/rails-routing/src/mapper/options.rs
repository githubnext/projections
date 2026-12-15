//! Keyword options of a routing call, in order, and how they read.

use crate::scope::Constraint;
use projections_extractor_ruby_support::{Call, Expr, Kind};

#[derive(Clone, Debug, Default)]
pub struct Options(pub Vec<(String, Expr)>);

impl Options {
    /// A call's keyword options with literal keys; `None` when a key is computed or a splat passes more.
    pub fn of(call: &Call) -> Option<Self> {
        if call.has_splat() {
            return None;
        }
        call.pairs()
            .map(|(key, value)| Some((key.name()?.to_owned(), value.clone())))
            .collect::<Option<Vec<_>>>()
            .map(Options)
    }

    /// Keyword options written in Ruby (`path: "v2", module: "v2"`), as a routing call would take them; fails unless
    /// `ruby` is only keyword options with literal keys.
    pub fn from_ruby(ruby: &str) -> anyhow::Result<Self> {
        let statements = projections_extractor_ruby_support::parse(&format!("options {ruby}\n"), "options")?;
        let call = match statements.as_slice() {
            [projections_extractor_ruby_support::Stmt::Expr(expr)] => expr.call(),
            _ => None,
        };
        call.filter(|call| {
            call.name == "options"
                && call.receiver.is_none()
                && call.block.is_none()
                && call.positional().next().is_none()
                && !call.args.is_empty()
        })
        .and_then(Options::of)
        .ok_or_else(|| anyhow::anyhow!("`{ruby}` isn't only keyword options with literal keys"))
    }

    /// A call's keyword options with literal keys, ignoring any other pairs.
    pub fn named(call: &Call) -> Self {
        Options(
            call.pairs()
                .filter_map(|(key, value)| Some((key.name()?.to_owned(), value.clone())))
                .collect(),
        )
    }

    pub fn get(&self, key: &str) -> Option<&Expr> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn has(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    pub fn take(&mut self, key: &str) -> Option<Expr> {
        let index = self.0.iter().position(|(k, _)| k == key)?;
        Some(self.0.remove(index).1)
    }

    /// A string or symbol option.
    pub fn name(&self, key: &str) -> Option<String> {
        self.get(key).and_then(Expr::name).map(str::to_owned)
    }

    /// A string, symbol or array of them.
    pub fn names(&self, key: &str) -> Option<Vec<String>> {
        self.get(key).and_then(Expr::names)
    }

    /// Whether the option is set to something other than `nil` or `false`.
    pub fn truthy(&self, key: &str) -> bool {
        self.get(key).is_some_and(|v| !matches!(v.kind, Kind::Nil | Kind::Bool(false)))
    }

    /// Whether the option is given as `nil` or `false`.
    pub fn falsy(&self, key: &str) -> bool {
        self.get(key).is_some_and(|v| matches!(v.kind, Kind::Nil | Kind::Bool(false)))
    }

    pub fn without(&self, keys: &[&str]) -> Options {
        Options(self.0.iter().filter(|(k, _)| !keys.contains(&k.as_str())).cloned().collect())
    }

    pub fn only(&self, keys: &[&str]) -> Options {
        Options(self.0.iter().filter(|(k, _)| keys.contains(&k.as_str())).cloned().collect())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A requirement or default as written: `id: /\d+/`, `format: :json`.
pub fn pair_text(key: &str, value: &Expr) -> String {
    format!("{key}: {}", value.text)
}

/// The entries of a constraints or defaults option: each pair of a hash, or
/// the whole expression (a lambda or constraint object).
pub fn entries(value: &Expr) -> Vec<String> {
    constraints(value).into_iter().map(|c| c.text).collect()
}

/// The entries of a constraints option, each with the key it constrains (a computed key or a constraint object has
/// none), as the declaring route's or resource's own until a block takes them (`Mapper::constrained`).
pub fn constraints(value: &Expr) -> Vec<Constraint> {
    match &value.kind {
        Kind::Hash(pairs) => pairs
            .iter()
            .map(|(k, v)| Constraint {
                key: k.name().map(str::to_owned),
                text: pair_text(k.name().unwrap_or(&k.text), v),
                regexp: matches!(v.kind, Kind::Regex(_)),
                own: true,
            })
            .collect(),
        _ => vec![Constraint {
            key: None,
            text: value.text.clone(),
            regexp: false,
            own: true,
        }],
    }
}

/// A requirement given as an option of its own: `id: /\d+/`.
pub fn requirement(key: &str, value: &Expr) -> Constraint {
    Constraint {
        key: Some(key.to_owned()),
        text: pair_text(key, value),
        regexp: matches!(value.kind, Kind::Regex(_)),
        own: true,
    }
}

/// Options that decide which routes exist and where: they must be literal.
/// Others (requirements, defaults, endpoints) are recorded as written.
const STRUCTURAL: [&str; 16] = [
    "path",
    "as",
    "controller",
    "action",
    "only",
    "except",
    "via",
    "on",
    "module",
    "param",
    "shallow",
    "shallow_path",
    "shallow_prefix",
    "format",
    "concerns",
    "at",
];

/// Whether the arguments that decide `call`'s routes are literal: its
/// positional arguments (unless `computed_positional`) and its structural
/// options. A hash-form path's endpoint (`get "/x" => redirect { ... }`) may be computed.
pub fn literal_arguments(call: &Call, computed_positional: bool) -> bool {
    (computed_positional || call.positional().all(Expr::literal))
        && call.pairs().all(|(key, value)| {
            key.literal() && (value.literal() || key.string().is_some() || key.name().is_some_and(|k| !STRUCTURAL.contains(&k)))
        })
}
