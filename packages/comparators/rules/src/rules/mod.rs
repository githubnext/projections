//! Reading a rules file into its model. Every expression is parsed once, with
//! its macros expanded and its calls instrumented for cost; functions are put
//! in dependency order, and a function may only call functions it doesn't
//! depend on, so evaluation always terminates. Every error names the line and
//! column it is about.

mod function;
mod model;
mod reader;
mod sections;
mod walk;

pub use model::{
    Check, Classify, ContextRule, Expression, Function, Location, Match, Metadata, NewStep, Param, Pass, Place, Rules, Source, Steps,
    Variable, diagnostic,
};
pub use walk::{calls, names};

use self::reader::Reader;
use crate::yaml::Document;
use cel::Env;
#[cfg(feature = "editing")]
use projections_engine::Diagnostic;
use projections_engine::Failure;
use std::collections::BTreeSet;
use std::sync::Arc;

pub const FORMAT: &str = "projections.comparator";

/// Names reserved for the default comparator's identity passes.
pub const DEFAULT_PASSES: [&str; 2] = ["exact", "claims"];

const KINDS: [&str; 3] = ["remove", "restructure", "add"];
const COLLECTIONS: [&str; 2] = ["entities", "relationships"];

pub fn environment() -> Arc<Env> {
    let mut env = Env::stdlib();
    env.add_extension(cel::extensions::strings).unwrap();
    env.add_extension(cel::extensions::lists).unwrap();
    env.add_extension(cel::extensions::math).unwrap();
    Arc::new(env)
}

fn identifier(name: &str) -> bool {
    name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A value the rules file's format says is a CEL expression, as written,
/// whether or not it parses: what an editor highlights.
#[cfg(feature = "editing")]
pub struct Site {
    pub path: String,
    pub source: String,
}

/// A rules file read for an editor: the model, as much of it as reads, and
/// every CEL value in the file.
#[cfg(feature = "editing")]
pub struct Reading {
    pub rules: Rules,
    pub errors: Vec<Diagnostic>,
    pub sites: Vec<Site>,
}

/// One CEL expression outside a rules file, such as an extractor's hook, compiled as a rules file's are: parsed, its
/// macros expanded and its calls instrumented for cost. Its problems name `path`, where it is written.
pub fn expression(source: &str, path: &str, env: &Env) -> Result<Expression, Failure> {
    // A macro's expansion copies its subject per case, so nested ones grow exponentially: bound it before expanding.
    if let Ok(parsed) = env.parser().parse(source) {
        if comprehension_depth(&parsed) > MAX_COMPREHENSION_DEPTH {
            let message = format!("This expression nests more than {MAX_COMPREHENSION_DEPTH} `map`s, `filter`s or other comprehensions");
            return Err(vec![projections_engine::Diagnostic::new("invalid-rules", path, &message)]);
        }
        if too_large(expanded_size(&parsed)) {
            let message =
                format!("This expression expands to more than {MAX_EXPANDED_NODES} nodes; simplify its nested `match`es or `template`s");
            return Err(vec![projections_engine::Diagnostic::new("invalid-rules", path, &message)]);
        }
    }
    let document = Document {
        value: serde_json::Value::String(source.to_owned()),
        ..Default::default()
    };
    let mut reader = Reader {
        env,
        #[cfg(feature = "editing")]
        tolerant: false,
        #[cfg(feature = "editing")]
        sites: Vec::new(),
        source: Source { document: &document },
        text: Arc::from(source),
        errors: Vec::new(),
        warnings: Vec::new(),
        chains: 0,
        params: Vec::new(),
        coverage: None,
    };
    let expression = reader.compile(&document.value, path);
    match expression {
        Some(expression) if reader.errors.is_empty() => Ok(expression),
        _ => Err(reader.errors),
    }
}

/// The most nodes a single expression outside a rules file may expand to.
pub const MAX_EXPANDED_NODES: u64 = 100_000;

/// Whether an expression of `size` nodes is past [`MAX_EXPANDED_NODES`].
fn too_large(size: u64) -> bool {
    size > MAX_EXPANDED_NODES
}

/// How many nodes `expr` has once its macros are expanded, at most: a `match` copies its subject into a test per case
/// (and expands it even with none), and a `template` copies its fields' values into its placeholders, its map of
/// fields discarded. Each node is sized once.
fn expanded_size(expr: &cel::common::ast::IdedExpr) -> u64 {
    use cel::common::ast::{EntryExpr, Expr, LiteralValue};
    let Expr::Call(call) = &expr.expr else {
        return crate::children::children(expr).fold(1, |total: u64, child| total.saturating_add(expanded_size(child)));
    };
    if call.target.is_none() && call.func_name == "match" && call.args.len() == 3 {
        let cases = match &call.args[1].expr {
            Expr::Map(map) => map.entries.len() as u64,
            _ => 0,
        };
        let subject = expanded_size(&call.args[0]);
        let rest = expanded_size(&call.args[1]).saturating_add(expanded_size(&call.args[2]));
        return cases
            .max(1)
            .saturating_mul(subject.saturating_add(2))
            .saturating_add(rest)
            .saturating_add(1);
    }
    if call.target.is_none()
        && call.func_name == "template"
        && let Some(Expr::Literal(LiteralValue::String(text))) = call.args.first().map(|arg| &arg.expr)
    {
        let placeholders = text.inner().matches('{').count() as u64;
        let largest = match call.args.get(1).map(|map| &map.expr) {
            Some(Expr::Map(map)) => map
                .entries
                .iter()
                .filter_map(|entry| match &entry.expr {
                    EntryExpr::MapEntry(entry) => Some(expanded_size(&entry.value)),
                    _ => None,
                })
                .max()
                .unwrap_or(1),
            _ => 1,
        };
        return placeholders.max(1).saturating_mul(largest).saturating_add(2);
    }
    crate::children::children(expr).fold(1, |total: u64, child| total.saturating_add(expanded_size(child)))
}

/// The most comprehensions (`map`, `filter`, `all`, `exists`…) an expression outside a rules file may nest: the checker
/// reads each one's body several times, so its work grows with the nesting's power.
pub const MAX_COMPREHENSION_DEPTH: usize = 6;

/// How deeply `expr` nests comprehensions.
fn comprehension_depth(expr: &cel::common::ast::IdedExpr) -> usize {
    let own = usize::from(matches!(expr.expr, cel::common::ast::Expr::Comprehension(_)));
    own + crate::children::children(expr).map(comprehension_depth).max().unwrap_or(0)
}

impl Rules {
    pub fn parse(document: &Document, env: &Env) -> Result<Self, Failure> {
        let (rules, reader) = Rules::read_with(document, env, false, false);
        if reader.errors.is_empty() { Ok(rules) } else { Err(reader.errors) }
    }

    /// Reads rules with coverage probes in every expression, and the
    /// inventory of what they count in [`Rules::coverage`].
    pub fn parse_for_coverage(document: &Document, env: &Env) -> Result<Self, Failure> {
        let (rules, reader) = Rules::read_with(document, env, false, true);
        if reader.errors.is_empty() { Ok(rules) } else { Err(reader.errors) }
    }

    /// Reads a rules file for an editor, keeping what reads despite errors
    /// when `tolerant`, and every CEL value.
    #[cfg(feature = "editing")]
    pub fn read(document: &Document, env: &Env, tolerant: bool) -> Reading {
        let (rules, reader) = Rules::read_with(document, env, tolerant, false);
        Reading {
            rules,
            errors: reader.errors,
            sites: reader.sites,
        }
    }

    fn read_with<'a>(document: &'a Document, env: &'a Env, tolerant: bool, coverage: bool) -> (Rules, Reader<'a>) {
        #[cfg(not(feature = "editing"))]
        let _ = tolerant;
        let mut reader = Reader {
            env,
            #[cfg(feature = "editing")]
            tolerant,
            #[cfg(feature = "editing")]
            sites: Vec::new(),
            source: Source { document },
            text: Arc::from(document.source.as_str()),
            errors: Vec::new(),
            warnings: Vec::new(),
            chains: 0,
            params: Vec::new(),
            coverage: coverage.then(|| crate::coverage::Builder::new(&document.source)),
        };
        let value = &document.value;
        let mut rules = reader.read(value);
        let mut uses = BTreeSet::new();
        for expression in rules.expressions() {
            names(&expression.parsed, &mut uses);
        }
        rules.uses = uses;
        rules.warnings = std::mem::take(&mut reader.warnings);
        rules.chains = reader.chains;
        rules.coverage = reader.coverage.take().map(crate::coverage::Builder::finish);
        (rules, reader)
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_EXPANDED_NODES, too_large};

    #[test]
    fn only_a_match_or_a_template_is_sized_by_its_copies() {
        let size = |source: &str| super::expanded_size(&super::environment().parser().parse(source).unwrap());
        // A conditional has three arguments, as a `match` does, and none is copied: its four nodes.
        assert_eq!(size("true ? 1 : 2"), 4);
        // A `match` copies its subject (one node) into a test per case (two nodes each, with the test).
        assert_eq!(size("match(x, {'a': 1, 'b': 2}, 0)"), 2 * (1 + 2) + 5 + 1 + 1);
    }

    #[test]
    fn the_expansion_bound_admits_exactly_its_maximum() {
        assert!(!too_large(MAX_EXPANDED_NODES));
        assert!(too_large(MAX_EXPANDED_NODES + 1));
    }
}
