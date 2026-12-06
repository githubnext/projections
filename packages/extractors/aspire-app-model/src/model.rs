//! Evaluates an AppHost's source as far as it can be read without running it:
//! the builder `DistributedApplication.CreateBuilder` returns, the resources
//! each `Add*` call on it (or on another resource) adds, the variables that
//! hold them, and what each chained call says about a resource. Helper
//! methods declared in the same file are followed with their arguments bound.
//! Whatever needs the program to run (a name computed at run time, a
//! resource a helper in another file returns) is recorded as unresolved.

mod configure;
mod eval;
mod resources;
mod statements;
mod values;

use crate::parse::{self, Item, Method};
use serde_json::{Map, Value as Json};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub(crate) use values::join;

/// An AppHost: the directory of its project (or file-based app) and what its source declares.
#[derive(Debug, Default)]
pub(crate) struct AppHost {
    pub directory: String,
    pub label: String,
    /// Its project file, when it has one (a file-based AppHost has none).
    pub project: Option<String>,
    pub files: Vec<String>,
    /// The projects its `Projects.*` types name: the class name to the project file's path.
    pub projects: BTreeMap<String, String>,
    pub resources: BTreeMap<String, Resource>,
    pub edges: BTreeMap<(String, String, String), Edge>,
    pub unresolved: Vec<Unresolved>,
}

#[derive(Debug)]
pub(crate) struct Resource {
    pub name: String,
    pub kind: &'static str,
    pub data: Map<String, Json>,
    pub endpoints: BTreeMap<String, Map<String, Json>>,
    pub calls: Vec<String>,
    pub conditional: bool,
    pub file: String,
    pub line: usize,
}

#[derive(Debug)]
pub(crate) struct Edge {
    /// The calls that make it, with what they name (`WithEnvironment(API_URL)`).
    pub via: BTreeSet<String>,
    pub conditional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Unresolved {
    pub file: String,
    pub line: usize,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Builder,
    Resource(String),
    /// Something of a resource: an endpoint (named when constant), its connection string, a property.
    Part(String, Option<String>),
    Str(String),
    /// What a condition chooses between: a variable assigned in a branch, a conditional expression, a helper's returns.
    Either(Vec<Value>),
    Unknown,
}

/// One value for `values`: the value they all are, else each that they may be.
fn merge(values: Vec<Value>) -> Value {
    let mut options: Vec<Value> = Vec::new();
    for value in values {
        let flat = match value {
            Value::Either(inner) => inner,
            other => vec![other],
        };
        for value in flat {
            if !options.contains(&value) {
                options.push(value);
            }
        }
    }
    match options.len() {
        0 => Value::Unknown,
        1 => options.pop().unwrap_or(Value::Unknown),
        _ => Value::Either(options),
    }
}

/// The locals of a helper being followed.
#[derive(Default)]
struct Frame {
    locals: HashMap<String, Value>,
    /// A local function's: it also sees the locals of the method it is declared in.
    closure: bool,
    /// How many conditions enclosed the call: more, and a statement is under one of the helper's own.
    entry: usize,
    /// What its `return`s under a condition give, and how many conditions that adds to what follows them.
    returns: Vec<Value>,
    diverged: usize,
}

/// Nested helper calls followed at most.
const MAX_DEPTH: usize = 16;

/// Reads one source file of `app`.
pub(crate) fn evaluate(app: &mut AppHost, file: &str, source: &str) {
    let tokens = crate::lexer::lex(source);
    let items = parse::items(&tokens);
    let mut methods = Vec::new();
    collect_methods(&items, &mut methods, false);
    let mut evaluator = Evaluator {
        app,
        file,
        methods: &methods,
        globals: HashMap::new(),
        frames: Vec::new(),
        conditional: 0,
    };
    evaluator.items(&items);
}

/// Whether a source file declares an AppHost: it calls `DistributedApplication.CreateBuilder`.
pub(crate) fn declares_app_host(source: &str) -> bool {
    if !source.contains("CreateBuilder") {
        return false;
    }
    let tokens = crate::lexer::lex(source);
    tokens
        .windows(3)
        .any(|window| window[0].keyword("DistributedApplication") && window[1].is(".") && window[2].keyword("CreateBuilder"))
}

/// The methods `items` declare; `local` when they are inside a method's body (local functions).
fn collect_methods<'a>(items: &'a [Item], methods: &mut Vec<Method<'a>>, local: bool) {
    for item in items {
        match item {
            Item::Statement(tokens) => {
                if let Some(method) = parse::method(tokens, None) {
                    methods.push(Method { local, ..method });
                }
            }
            Item::Block { head, body } => match parse::method(head, Some(body)) {
                Some(method) => {
                    methods.push(Method { local, ..method });
                    collect_methods(body, methods, true);
                }
                None => collect_methods(body, methods, local),
            },
        }
    }
}

struct Evaluator<'a, 'm> {
    app: &'a mut AppHost,
    file: &'a str,
    methods: &'a [Method<'m>],
    globals: HashMap<String, Value>,
    /// The helpers being followed, innermost last.
    frames: Vec<Frame>,
    /// How many conditions or loops enclose what is being read.
    conditional: usize,
}

const CONDITIONS: [&str; 7] = ["if", "else", "while", "for", "foreach", "switch", "catch"];
