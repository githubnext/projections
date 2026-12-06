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

/// The resource a value is, or is part of, and the endpoint it names.
pub(super) fn target(value: &Value) -> Option<(String, Option<String>)> {
    match value {
        Value::Resource(resource) => Some((resource.clone(), None)),
        Value::Part(resource, endpoint) => Some((resource.clone(), endpoint.clone())),
        _ => None,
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

/// The index of the argument for parameter `name`: named, else the `position`th positional one.
pub(super) fn argument(args: &[Arg], name: &str, position: usize) -> Option<usize> {
    if let Some(at) = args.iter().position(|arg| arg.name.as_deref() == Some(name)) {
        return Some(at);
    }
    let positional: Vec<usize> = args
        .iter()
        .enumerate()
        .filter(|(_, arg)| arg.name.is_none())
        .map(|(at, _)| at)
        .collect();
    positional.get(position).copied()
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
