//! Objects and collections a helper builds and returns, their members, the `foreach` loops over them, and the type
//! arguments a generic helper is called with.

use super::{Evaluator, Value, merge};
use crate::lexer::Token;
use crate::parse;

impl Evaluator<'_, '_> {
    /// Binds a `foreach` loop's variable (`foreach (var database in databases)`) to each element it iterates, for its
    /// body only: the name and what it held before, which [`Self::restore`] puts back after the body.
    pub(super) fn foreach(&mut self, head: &[Token]) -> Option<(String, Option<Value>)> {
        let close = parse::closing(head, 1)?;
        let inner = &head[2..close];
        let at = inner.iter().position(|t| t.keyword("in"))?;
        let collection = self.eval(&parse::expression(&inner[at + 1..]));
        // A deconstruction (`var (name, value)`) binds nothing it can follow.
        let name = inner[..at].last().and_then(Token::ident)?.to_owned();
        let previous = self.locals().insert(name.clone(), super::objects::elements(collection));
        Some((name, previous))
    }

    /// Puts back what `name` held before a loop bound it, or unbinds it.
    pub(super) fn restore(&mut self, name: &str, previous: Option<Value>) {
        let locals = self.locals();
        match previous {
            Some(value) => locals.insert(name.to_owned(), value),
            None => locals.remove(name),
        };
    }

    /// Type arguments as the helpers being followed bind them: `TProject` is the `Projects.Api` it was called with.
    pub(super) fn types(&self, generics: &[String]) -> Vec<String> {
        generics
            .iter()
            .map(|generic| {
                for frame in self.frames.iter().rev() {
                    if let Some(bound) = frame.types.get(generic) {
                        return bound.clone();
                    }
                    if !frame.closure {
                        break;
                    }
                }
                generic.clone()
            })
            .collect()
    }
}

/// A member of a value: of a resource, a part of it (its `Resource` is itself); of an object, the value it set, else
/// (a property it computes, such as one listing its members) any of those it holds when it names each.
pub(super) fn member(value: Value, name: &str) -> Value {
    match value {
        Value::Resource(resource) if name == "Resource" => Value::Resource(resource),
        Value::Resource(resource) | Value::Part(resource, _) => Value::Part(resource, None),
        Value::Object(members) => {
            if let Some((_, value)) = members.iter().rev().find(|(member, _)| member.as_deref() == Some(name)) {
                return value.clone();
            }
            if members.iter().any(|(member, _)| member.is_none()) {
                return Value::Unknown;
            }
            merge(
                members
                    .into_iter()
                    .map(|(_, value)| value)
                    .filter(|value| *value != Value::Unknown)
                    .collect(),
            )
        }
        Value::Either(options) => merge(options.into_iter().map(|option| member(option, name)).collect()),
        _ => Value::Unknown,
    }
}

/// What iterating a value gives: each element of a collection, or of each a condition chooses between. A resource
/// among them is one already (an object's computed property, such as one listing its members, is any of them).
pub(super) fn elements(value: Value) -> Value {
    match value {
        Value::Object(members) => merge(
            members
                .into_iter()
                .map(|(_, value)| value)
                .filter(|value| *value != Value::Unknown)
                .collect(),
        ),
        Value::Either(options) => merge(options.into_iter().map(elements).collect()),
        Value::Resource(_) | Value::Part(..) => value,
        _ => Value::Unknown,
    }
}
