//! The part of Python a migration module is written in, read without Python:
//! imports, top-level assignments, classes and the assignments in their
//! bodies, whose values are literals, names, attribute paths and calls, and
//! the forms a list of operations is built with (`a + b`, a starred item, a
//! list comprehension). Anything else (another operator, a lambda, an
//! f-string) is kept as its source text, never evaluated.

mod atoms;
mod comprehensions;
mod imports;
mod lex;
mod parser;
mod render;
mod strings;

#[cfg(test)]
mod tests;

pub use render::render;

use anyhow::{Result, bail};
use imports::{from_imports, imports};
use lex::{Kind, Line, tokenize};
use parser::Parser;
use std::collections::BTreeMap;

/// A Python expression, as far as a migration needs one read.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Str(String),
    Number(String),
    Bool(bool),
    None,
    Name(String),
    Attribute(Box<Expr>, String),
    Call(Call),
    List(Vec<Expr>),
    Tuple(Vec<Expr>),
    Set(Vec<Expr>),
    Dict(Vec<(Expr, Expr)>),
    /// `a + b + …`: its operands, and its source text.
    Sum(Vec<Expr>, String),
    /// `*items` in a list or tuple, which unpacks into it.
    Starred(Box<Expr>),
    /// `[element for name in iterable if condition …]`.
    Comprehension(Box<Comprehension>),
    /// Anything else, as its source text.
    Opaque(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Comprehension {
    pub element: Expr,
    pub clauses: Vec<Clause>,
    /// The source text.
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Clause {
    /// `for name in iterable`, or `for a, b in iterable`: the names each item binds.
    For(Vec<String>, Expr),
    If(Condition),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Condition {
    /// `left == right`, `!=`, `in` or `not in`.
    Compare(Expr, Comparison, Expr),
    /// Any other condition, as its source text.
    Opaque(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Comparison {
    Equal,
    NotEqual,
    In,
    NotIn,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub function: Box<Expr>,
    pub args: Vec<Expr>,
    pub kwargs: Vec<(String, Expr)>,
    pub line: usize,
}

impl Call {
    /// The keyword argument `name`, or else the positional argument at `position`.
    pub fn arg(&self, position: usize, name: &str) -> Option<&Expr> {
        self.kwarg(name).or_else(|| self.args.get(position))
    }

    pub fn kwarg(&self, name: &str) -> Option<&Expr> {
        self.kwargs.iter().find(|(key, _)| key == name).map(|(_, value)| value)
    }
}

impl Expr {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Expr::Str(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Expr::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            Expr::Number(text) => text.replace('_', "").parse().ok(),
            _ => None,
        }
    }

    /// The items of a list, tuple or set; `None` for one a starred item unpacks into.
    pub fn items(&self) -> Option<&[Expr]> {
        match self {
            Expr::List(items) | Expr::Tuple(items) | Expr::Set(items) if !items.iter().any(|item| matches!(item, Expr::Starred(_))) => {
                Some(items)
            }
            _ => None,
        }
    }

    pub fn is_none(&self) -> bool {
        matches!(self, Expr::None)
    }
}

/// A module: what its imports bind, its top-level assignments and its classes' assignments.
#[derive(Debug, Default)]
pub struct Module {
    /// Each name an import binds, and the dotted path it binds it to.
    pub imports: BTreeMap<String, String>,
    /// The module's own `name = value` statements at its top level, in
    /// order, with their lines; those it couldn't read are left out.
    pub assignments: Vec<(String, Expr, usize)>,
    pub classes: Vec<Class>,
}

#[derive(Debug)]
pub struct Class {
    pub name: String,
    pub line: usize,
    /// The class body's `name = value` assignments, in order, with their lines.
    pub assignments: Vec<(String, Expr, usize)>,
}

impl Class {
    pub fn get(&self, name: &str) -> Option<&Expr> {
        self.assignments
            .iter()
            .rev()
            .find(|(key, ..)| key == name)
            .map(|(_, value, _)| value)
    }
}

impl Module {
    /// The value the top-level assignment to `name` last gave it before `line`.
    pub fn value(&self, name: &str, line: usize) -> Option<(&Expr, usize)> {
        self.assignments
            .iter()
            .rev()
            .find(|(key, _, at)| key == name && *at < line)
            .map(|(_, value, at)| (value, *at))
    }

    /// The dotted path a name or attribute path refers to: its first name
    /// through the module's imports.
    pub fn dotted(&self, expr: &Expr) -> Option<String> {
        match expr {
            Expr::Name(name) => Some(self.imports.get(name).cloned().unwrap_or_else(|| name.clone())),
            Expr::Attribute(base, attribute) => Some(format!("{}.{attribute}", self.dotted(base)?)),
            _ => None,
        }
    }
}

/// Reads `source` (at `path`, in the package `package`, against which
/// relative imports resolve): its imports, its top-level assignments and its
/// top-level classes with the assignments in their bodies. Functions and
/// other statements are passed over unread.
pub fn parse(source: &str, path: &str, package: &str) -> Result<Module> {
    let lines = tokenize(source, path)?;
    let mut module = Module::default();
    let mut index = 0;
    while index < lines.len() {
        let line = &lines[index];
        index += 1;
        if line.indent != 0 {
            continue;
        }
        let first = &line.tokens[0];
        match (&first.kind, first.text.as_str()) {
            (Kind::Name, "import") => imports(&line.tokens[1..], &mut module.imports),
            (Kind::Name, "from") => from_imports(&line.tokens[1..], package, &mut module.imports),
            (Kind::Name, "class") => {
                let body_start = index;
                while index < lines.len() && lines[index].indent > 0 {
                    index += 1;
                }
                module.classes.push(class(line, &lines[body_start..index], source, path)?);
            }
            // A module-level value a class may name; one that can't be read is passed over.
            (Kind::Name, _) => {
                if let Ok(Some(assignment)) = assignment(line, source, path) {
                    module.assignments.push(assignment);
                }
            }
            _ => {}
        }
    }
    Ok(module)
}

/// A `name = value` statement's name, value and line; `None` for another statement.
fn assignment(line: &Line, source: &str, path: &str) -> Result<Option<(String, Expr, usize)>> {
    let tokens = &line.tokens;
    let (Some(target), Some(equals)) = (tokens.first(), tokens.get(1)) else {
        return Ok(None);
    };
    if target.kind != Kind::Name || equals.kind != Kind::Op || equals.text != "=" {
        return Ok(None);
    }
    let mut parser = Parser {
        tokens: &tokens[2..],
        position: 0,
        source,
        path,
    };
    let value = parser.expression()?;
    if parser.position < parser.tokens.len() {
        // `a = b, c`: a tuple without brackets.
        let mut items = vec![value];
        while parser.peek_op(",") {
            parser.position += 1;
            if parser.peek().is_none() {
                break;
            }
            items.push(parser.expression()?);
        }
        if parser.position < parser.tokens.len() {
            bail!("{path}:{}: can't read the assignment to {}", target.line, target.text);
        }
        return Ok(Some((target.text.clone(), Expr::Tuple(items), target.line)));
    }
    Ok(Some((target.text.clone(), value, target.line)))
}

fn class(header: &Line, body: &[Line], source: &str, path: &str) -> Result<Class> {
    let tokens = &header.tokens;
    let name = tokens.get(1).map(|t| t.text.clone()).unwrap_or_default();
    let mut assignments = Vec::new();
    // The class body's own statements, at its first line's indentation; a method's body is deeper.
    let indent = body.first().map_or(0, |line| line.indent);
    for line in body.iter().filter(|line| line.indent == indent) {
        if let Some(assignment) = assignment(line, source, path)? {
            assignments.push(assignment);
        }
    }
    Ok(Class {
        name,
        line: tokens[0].line,
        assignments,
    })
}
