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
    Check, Classify, ContextRule, Expression, Function, Groups, Location, Match, Metadata, NewStep, Param, Pass, Place, Reads, Rules,
    Source, Steps, Variable, diagnostic,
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
        // A function's parameters are its own, not the inputs of the same
        // names. Each function follows those it calls, so what they read of
        // their parameters is known when it calls them.
        let mut reads = Reads::None;
        let mut functions = walk::ParamReads::new();
        for function in &rules.functions {
            let params: Vec<&str> = function.params.iter().map(|param| param.name.as_str()).collect();
            let mut locals = Reads::None;
            for expression in function.expressions() {
                walk::reads(&expression.parsed, &params, &functions, &mut reads, &mut locals);
            }
            functions.insert(function.name.clone(), params.iter().map(|param| locals.field(param)).collect());
        }
        for expression in rules.section_expressions() {
            walk::reads(&expression.parsed, &[], &functions, &mut reads, &mut Reads::None);
        }
        rules.reads = reads;
        rules.warnings = std::mem::take(&mut reader.warnings);
        rules.chains = reader.chains;
        rules.coverage = reader.coverage.take().map(crate::coverage::Builder::finish);
        (rules, reader)
    }
}

#[cfg(test)]
mod tests {
    use super::{Reads, Rules};

    #[test]
    fn rules_read_only_the_fields_of_an_input_their_expressions_reach() {
        let document = crate::yaml::parse(
            r#"
format: projections.comparator
version: 0
functions:
  ecosystem:
    params: [extraction]
    body: "extraction.?metadata.?ecosystem.orValue('')"
  known:
    params: [side, id]
    body: "id in lookup[side].entities"
  first:
    params: [before]
    body: "before[0]"
  ignores:
    params: [value]
    body: "true"
metadata:
  values:
    ecosystem: "ecosystem(before)"
    known: "known('after', 'x')"
    first: "first([1])"
    items: "has(after.schema) ? size(after.entities) : 0"
    ignored: "ignores(after.metadata.files)"
"#,
        )
        .unwrap();
        let rules = Rules::parse(&document, &super::environment()).unwrap();
        let read = |name: &str| format!("{:?}", rules.reads.field(name));
        // Through a function, as its parameter's fields; a parameter named `before` is its own.
        assert_eq!(read("before"), r#"Fields({"metadata": Fields({"ecosystem": All})})"#);
        // `has` reads a field, and a library function all of what it is given. An argument is evaluated even when
        // its function doesn't read it.
        assert_eq!(
            read("after"),
            r#"Fields({"entities": All, "metadata": Fields({"files": All}), "schema": All})"#
        );
        // A computed index reads any field.
        assert_eq!(read("lookup"), r#"Fields({"*": Fields({"entities": All})})"#);
        assert_eq!(rules.reads.field("lookup").field("before").field("relationships"), Reads::None);
    }

    #[test]
    fn an_operator_reads_its_operands_not_a_field_named_by_one() {
        // `_==_` is a global call of two arguments, as an index is, but `'graph'` names no field of `before.schema`.
        let text = "format: projections.comparator\nversion: 0\nmetadata:\n  values:\n    graph: \"before.schema == 'graph'\"\n";
        let rules = Rules::parse(&crate::yaml::parse(text).unwrap(), &super::environment()).unwrap();
        assert_eq!(format!("{:?}", rules.reads.field("before")), r#"Fields({"schema": All})"#);
    }

    #[test]
    fn reads_through_branching_functions_stay_bounded() {
        // Each function passes two fields of its parameter to the one before: 2^40 paths, unbounded.
        let mut functions = String::from("  f0:\n    params: [x]\n    body: has(x.leaf)\n");
        for level in 1..40 {
            let previous = level - 1;
            functions += &format!("  f{level}:\n    params: [x]\n    body: f{previous}(x.a) && f{previous}(x.b)\n");
        }
        let text =
            format!("format: projections.comparator\nversion: 0\nfunctions:\n{functions}metadata:\n  values:\n    deep: f39(before)\n");
        let rules = Rules::parse(&crate::yaml::parse(&text).unwrap(), &super::environment()).unwrap();
        assert_eq!(rules.reads.field("before"), Reads::All);
    }
}
