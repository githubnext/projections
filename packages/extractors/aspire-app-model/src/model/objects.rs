//! Objects and collections a helper builds and returns, their members, and the type arguments a generic helper is
//! called with.

use super::{Evaluator, Value, merge};

impl Evaluator<'_, '_> {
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
