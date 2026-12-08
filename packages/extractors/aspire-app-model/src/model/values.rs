//! Recording relationships and unresolved calls, and reading arguments' values.

use super::{Edge, Evaluator, Unresolved, Value};
use crate::parse::{Arg, Expr};
use std::collections::BTreeSet;

impl Evaluator<'_, '_> {
    pub(super) fn edge(&mut self, kind: &str, from: &str, to: &str, via: String) {
        if from == to {
            return;
        }
        let conditional = self.conditional > 0;
        let edge = self
            .app
            .edges
            .entry((kind.to_owned(), from.to_owned(), to.to_owned()))
            .or_insert_with(|| Edge {
                via: BTreeSet::new(),
                conditional,
            });
        edge.via.insert(via);
        edge.conditional &= conditional;
    }

    /// Relationships of `kind` from `from` to the resource `value` is, or to each a condition chooses between (made
    /// conditional), named by `via` with the endpoint the value names. Whether there is any.
    pub(super) fn link(&mut self, kind: &str, from: &str, value: &Value, via: impl Fn(Option<&str>) -> String) -> bool {
        let found = targets(value);
        let alternatives = usize::from(matches!(value, Value::Either(_)));
        self.conditional += alternatives;
        for (to, endpoint) in &found {
            self.edge(kind, from, to, via(endpoint.as_deref()));
        }
        self.conditional -= alternatives;
        !found.is_empty()
    }

    /// An expression the reader doesn't follow (`x is T t`, an operator): a call it makes on a builder to add a resource
    /// (`.AddRedis(…)`) is listed as unresolved rather than skipped.
    pub(super) fn unread(&mut self, text: &str) {
        if !text.contains(".Add") {
            return;
        }
        let tokens = crate::lexer::lex(text);
        let mut at = 0;
        while at < tokens.len() {
            let Some(member) = crate::parse::member_access(&tokens, at) else {
                at += 1;
                continue;
            };
            // On from the name: `?` and `.` written apart are one access.
            at = member;
            let called = tokens.get(member + 1).is_some_and(|t| t.is("(") || t.is("<"));
            if called && let Some(name) = tokens.get(member).and_then(|t| t.ident()).filter(|name| crate::kinds::adds(name)) {
                let line = self.line;
                self.unresolved(
                    line,
                    format!("{name}: called in an expression that isn't read statically, so what it adds isn't drawn"),
                );
            }
        }
    }

    pub(super) fn unresolved(&mut self, line: usize, message: String) {
        self.app.unresolved.push(Unresolved {
            file: self.file.to_owned(),
            line,
            message,
        });
    }

    /// A path an AppHost names, relative to its directory, as a repository path.
    pub(super) fn path(&self, path: &str) -> String {
        join(&self.app.directory, path)
    }
}

/// The relationship a call makes from the resource it is called on.
pub(super) fn relationship(method: &str) -> Option<&'static str> {
    match method {
        "WithReference" => Some("references"),
        "WaitFor" | "WaitForStart" | "WaitForCompletion" => Some("waits-for"),
        "WithParentRelationship" => Some("parent"),
        _ => None,
    }
}

/// The resources a value is, or is part of (each, for what a condition chooses between), with the endpoint it names.
fn targets(value: &Value) -> Vec<(String, Option<String>)> {
    match value {
        Value::Resource(resource) => vec![(resource.clone(), None)],
        Value::Part(resource, endpoint) => vec![(resource.clone(), endpoint.clone())],
        Value::Either(options) => options.iter().flat_map(targets).collect(),
        _ => Vec::new(),
    }
}

pub(super) fn string(value: &Value) -> Option<String> {
    match value {
        Value::Str(text) => Some(text.clone()),
        _ => None,
    }
}

pub(super) fn integer(arg: &Arg) -> Option<i64> {
    match &arg.value {
        Expr::Other(text) => text.replace('_', "").parse().ok(),
        _ => None,
    }
}

/// The index of the argument for parameter `name`, the `position`th: named, else the unnamed argument in that
/// position (C# allows an unnamed argument after named ones only when those are in their own positions).
pub(super) fn argument(args: &[Arg], name: &str, position: usize) -> Option<usize> {
    if let Some(at) = args.iter().position(|arg| arg.name.as_deref() == Some(name)) {
        return Some(at);
    }
    args.get(position).filter(|arg| arg.name.is_none()).map(|_| position)
}

/// `path`, as a project file or AppHost names it, relative to the repository directory `directory`, normalized.
/// MSBuild separates a path's segments with `\` or `/` on every operating system.
pub(crate) fn join(directory: &str, path: &str) -> String {
    let rooted = path.starts_with(['/', '\\']);
    let mut parts: Vec<&str> = if rooted || directory == "." {
        Vec::new()
    } else {
        directory.split('/').collect()
    };
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    // Outside the repository: as written.
                    return path.to_owned();
                }
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() { ".".to_owned() } else { parts.join("/") }
}

pub(super) fn is_true(expr: &Expr) -> bool {
    matches!(expr, Expr::Name(name) if name == "true")
}
