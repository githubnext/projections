//! Structural rules files (`rules.yaml`) and their tests for editors: the same tokens, hovers and completions as
//! comparator files, over what a structural rules expression sees. Each expression's variables are what the rules
//! reader says it can see: `item` (an entity, or in a relationship's selector or rule a relationship) with `from` and
//! `to` (a relationship's ends), and in a `message`, `violation` (its keys) and a `never` rule's `path`. Every
//! expression can call CEL's own functions, `prose.*`, `entity(id)`, `tables.<name>.row(entity)` and, in a file that
//! names a token estimator, `tokens(text)`.

use crate::Analysis;
use crate::map::{lines, locate};
use crate::tokens;
use projections_comparator_rules::check::Scope;
use projections_comparator_rules::structural::{self, Rules};
use projections_comparator_rules::types::{self, Ty};
use projections_comparator_rules::yaml;
use serde_json::{Map, Value, json};
use std::collections::{BTreeSet, HashMap};

/// The library namespaces a structural rules expression can call into: CEL's own, `prose` and the file's `tables`.
pub const NAMESPACES: [&str; 6] = ["math", "lists", "strings", "optional", "prose", "tables"];

/// What each variable of a structural rules expression is.
pub const INPUTS: &[(&str, &str)] = &[
    (
        "item",
        "The item judged: an entity, or in a relationship's selector or rule, the relationship.",
    ),
    ("from", "The relationship's source entity."),
    ("to", "The relationship's target entity."),
    (
        "violation",
        "The violation's keys, such as `from` and `to`, or `entity`, `field` and `value`.",
    ),
    (
        "path",
        "A `never` rule's entities from `from` to `to`, in order: the shortest path, for `reach: transitive`.",
    ),
];

/// A structural rules file's language for an editor: its functions, as the comparator file's own functions are
/// written (so hovers and completions show them alike), and its tables.
pub struct Structural {
    pub functions: Map<String, Value>,
    pub tables: Vec<String>,
}

/// A variable's type, from the variables its expression sees.
fn variable_type(name: &str, variables: &[&str]) -> Ty {
    let parse = |text: &str| types::parse(text).unwrap_or(Ty::Dyn);
    match name {
        "item" if variables.contains(&"from") => parse("Relationship"),
        "item" | "from" | "to" => parse("Entity"),
        "violation" => parse("map<string, dyn>"),
        "path" => parse("list<Entity>"),
        _ => Ty::Dyn,
    }
}

/// The functions every expression can call, and `tokens()` when the file names an estimator.
fn functions(tokens: bool) -> Map<String, Value> {
    let mut functions = Map::new();
    functions.insert(
        "entity".to_owned(),
        json!({"params": [{"name": "id", "type": "string"}], "returns": "Entity",
            "description": "The entity with this ID, from anywhere in the extraction, or `null` when it has none."}),
    );
    if tokens {
        functions.insert(
            "tokens".to_owned(),
            json!({"params": [{"name": "text", "type": "string"}, {"name": "family", "type": "string"}], "returns": "int",
                "description": "How many tokens a model counts in `text`, estimated with the file's token estimator: `tokens(text)` for the file's family, `tokens(text, family)` for another."}),
        );
    }
    functions
}

impl Analysis {
    /// A structural rules file, read for an editor: every expression the reader finds, with the variables it sees.
    pub fn structural(source: &str) -> Analysis {
        let (Ok(document), Some(sites)) = (yaml::parse(source), structural::sites(source)) else {
            let mut empty = Analysis::new("");
            empty.structural = Some(Structural {
                functions: functions(false),
                tables: Vec::new(),
            });
            return empty;
        };
        let source_lines = lines(source);
        let mut scopes = HashMap::new();
        let mut cels = Vec::new();
        for site in &sites.sites {
            let scope = site.variables.iter().fold(Scope::default(), |scope, name| {
                scope.with(name, variable_type(name, &site.variables))
            });
            scopes.insert(site.path.clone(), scope);
            cels.push(crate::Cel {
                path: site.path.clone(),
                chars: site.source.chars().collect(),
                places: match document.positions.get(&site.path) {
                    Some(position) => locate(&source_lines, position, &site.source),
                    None => vec![None; site.source.chars().count()],
                },
                lexemes: tokens::lex(&site.source),
            });
        }
        Analysis {
            document: Some(document),
            scopes,
            cels,
            types: Vec::new(),
            options: BTreeSet::new(),
            structural: Some(Structural {
                functions: functions(sites.tokens),
                tables: sites.tables,
            }),
        }
    }
}

/// `Line N, column M: message`, as every located diagnostic is written.
fn located(message: &str) -> Option<(usize, usize, &str)> {
    let rest = message.strip_prefix("Line ")?;
    let (line, rest) = rest.split_once(", column ")?;
    let (column, rest) = rest.split_once(": ")?;
    Some((line.parse().ok()?, column.parse().ok()?, rest))
}

/// What loading a structural rules file reports, or, with the rules file's text, a rule tests file: at its line and
/// column, as the comparator file's diagnostics are. A tests file is read, never run (running it is the test runner's,
/// not typing's), against its rules; without them, or when they don't load, everything but the rules its cases name.
pub fn diagnostics(source: &str, tests: bool, rules: Option<&str>) -> Vec<Value> {
    let failure = if tests {
        match rules.map(Rules::from_yaml) {
            Some(Ok(rules)) => rules.check_tests(source).err().unwrap_or_default(),
            _ => structural::check_tests(source).err().unwrap_or_default(),
        }
    } else {
        Rules::from_yaml(source).err().unwrap_or_default()
    };
    let analysis = (!tests).then(|| Analysis::structural(source));
    failure
        .iter()
        .map(|diagnostic| {
            let (line, column, message) = match located(&diagnostic.message) {
                Some((line, column, message)) => (line, column, message),
                None => {
                    let (line, column) = crate::diagnostics::pointer_position(source, &diagnostic.path);
                    (line, column, diagnostic.message.as_str())
                }
            };
            crate::diagnostics::item(
                "error",
                &diagnostic.code,
                &diagnostic.path,
                message,
                (line, column),
                analysis.as_ref(),
                source,
            )
        })
        .collect()
}
