//! Collections an AppHost builds from what it knows: LINQ's `Select`, `ToDictionary` and `ForEach` over a known
//! collection run their lambdas for each element, a dictionary's entries keep their keys, and an index into one is the
//! element it names.

use super::objects::elements;
use super::{Evaluator, Frame, MAX_DEPTH, Value, merge};
use crate::parse::{Arg, Expr, LambdaBody};

/// The methods LINQ runs a lambda for each element with, and those whose result is the collection itself (filtered or
/// reordered, which reading every element over-approximates).
const EACH: [&str; 3] = ["Select", "ToDictionary", "ForEach"];
const SAME: [&str; 12] = [
    "Where",
    "OrderBy",
    "OrderByDescending",
    "ThenBy",
    "ThenByDescending",
    "Distinct",
    "DistinctBy",
    "ToList",
    "ToArray",
    "ToHashSet",
    "AsEnumerable",
    "Reverse",
];

impl Evaluator<'_, '_> {
    /// `target[key]`: the entry a dictionary keyed by constants (or enum members) has for the key, else any of its
    /// values.
    pub(super) fn index(&mut self, target: &Expr, key: &Expr) -> Value {
        let target = self.eval(target);
        // A constant position: `queues[0]`.
        if let Expr::Other(text) = key
            && let Ok(position) = text.parse::<usize>()
            && let Value::Object(members) = &target
            && members.iter().all(|(name, _)| name.is_none())
        {
            return members.get(position).map_or(Value::Unknown, |(_, value)| value.clone());
        }
        let key = self.eval(key);
        entry(target, key_name(&key).as_deref())
    }

    /// A call on a collection: LINQ's `Select`, `ToDictionary` and `ForEach` run their lambdas for each element, and the
    /// methods that filter or reorder it are the collection; `None` when `receiver` isn't one.
    pub(super) fn collection_call(&mut self, receiver: &Value, name: &str, args: &[Arg]) -> Option<Value> {
        let Value::Object(members) = receiver else {
            return None;
        };
        let each = EACH.contains(&name);
        if !each && !SAME.contains(&name) {
            return None;
        }
        // The lambdas in the order the method takes them: `keySelector` before `elementSelector`, however written.
        let mut lambdas: Vec<(usize, &[String], &LambdaBody)> = args
            .iter()
            .enumerate()
            .filter_map(|(position, arg)| match &arg.value {
                Expr::Lambda { parameters, body } => {
                    let rank = match arg.name.as_deref() {
                        Some("keySelector") => 0,
                        Some("elementSelector") => 1,
                        _ => position,
                    };
                    Some((rank, parameters.as_slice(), body))
                }
                _ => None,
            })
            .collect();
        lambdas.sort_by_key(|(rank, ..)| *rank);
        // Any other argument (a comparer) is read once, for what it calls.
        for arg in args.iter().filter(|arg| !matches!(arg.value, Expr::Lambda { .. })) {
            self.eval(&arg.value);
        }
        // A dictionary's elements are its entries, each with its `Key` and `Value`.
        let elements: Vec<Value> = members
            .iter()
            .map(|(key, value)| match key.as_deref() {
                Some(key) if key != UNORDERED => Value::Object(vec![
                    (Some("Key".to_owned()), self.key_value(key)),
                    (Some("Value".to_owned()), value.clone()),
                ]),
                _ => value.clone(),
            })
            .collect();
        // Each element's result of each lambda, which run for every element (a filter's only for some).
        let results: Vec<Vec<Value>> = elements
            .iter()
            .map(|element| {
                lambdas
                    .iter()
                    .map(|(_, parameters, body)| self.lambda(parameters, body, std::slice::from_ref(element), !each))
                    .collect()
            })
            .collect();
        Some(match name {
            // Each element's result, where the element was (unknown, when its position was).
            "Select" => Value::Object(
                results
                    .into_iter()
                    .zip(members)
                    .map(|(mut values, (key, _))| {
                        let position = key.as_deref().filter(|key| *key == UNORDERED).map(str::to_owned);
                        (position, values.pop().unwrap_or(Value::Unknown))
                    })
                    .collect(),
            ),
            "ToDictionary" => Value::Object(
                elements
                    .into_iter()
                    .zip(results)
                    .map(|(element, values)| {
                        let (key, value) = match values.as_slice() {
                            [key, value, ..] => (key.clone(), value.clone()),
                            [key] => (key.clone(), element),
                            [] => (element.clone(), element),
                        };
                        (key_name(&key), value)
                    })
                    .collect(),
            ),
            "ForEach" => Value::Unknown,
            // These keep each element where it was.
            "ToList" | "ToArray" | "AsEnumerable" => receiver.clone(),
            // Filtered or reordered: the elements it may have, at positions that aren't known.
            _ if members.iter().all(|(key, _)| key.is_none() || key.as_deref() == Some(UNORDERED)) => Value::Object(
                members
                    .iter()
                    .map(|(_, value)| (Some(UNORDERED.to_owned()), value.clone()))
                    .collect(),
            ),
            _ => receiver.clone(),
        })
    }

    /// Runs a lambda with its parameters bound to `arguments` (the rest unknown), as a closure over the locals where it
    /// is written: its value, or what its `return`s give. `conditional` when it may not run.
    pub(super) fn lambda(&mut self, parameters: &[String], body: &LambdaBody, arguments: &[Value], conditional: bool) -> Value {
        if self.frames.len() >= MAX_DEPTH {
            return Value::Unknown;
        }
        self.conditional += usize::from(conditional);
        let mut frame = Frame {
            closure: true,
            entry: self.conditional,
            compiled: self.compiled,
            ..Frame::default()
        };
        for (index, parameter) in parameters.iter().enumerate() {
            frame
                .locals
                .insert(parameter.clone(), arguments.get(index).cloned().unwrap_or(Value::Unknown));
        }
        self.frames.push(frame);
        let line = self.line;
        let result = match body {
            LambdaBody::Expression(expr) => Some(self.eval(expr)),
            LambdaBody::Block(items) => self.items(items),
        };
        self.line = line;
        let frame = self.frames.pop().unwrap_or_default();
        self.conditional -= frame.diverged;
        self.conditional -= usize::from(conditional);
        let mut returns = frame.returns;
        returns.extend(result);
        merge(returns)
    }
}

/// The name a collection marks each element of with, when it has filtered or reordered them, whose positions are then
/// unknown.
const UNORDERED: &str = "*";

/// The name of a dictionary's entry for `key`: a string's value, an enum member's `Type.Member`.
fn key_name(key: &Value) -> Option<String> {
    match key {
        Value::Enum(type_name, member) => Some(format!("{type_name}.{member}")),
        Value::Str(text) => Some(text.clone()),
        _ => None,
    }
}

impl Evaluator<'_, '_> {
    /// A dictionary entry's key, from its name: an enum member's, else a string.
    fn key_value(&self, key: &str) -> Value {
        if let Some((type_name, member)) = key.split_once('.')
            && self
                .enums
                .get(type_name)
                .is_some_and(|declared| declared.members.iter().any(|known| known == member))
        {
            return Value::Enum(type_name.to_owned(), member.to_owned());
        }
        Value::Str(key.to_owned())
    }
}

/// The entry of a collection `key` names, else any of its elements.
fn entry(target: Value, key: Option<&str>) -> Value {
    match target {
        Value::Object(members) => {
            if let Some(key) = key
                && let Some((_, value)) = members.iter().find(|(member, _)| member.as_deref() == Some(key))
            {
                return value.clone();
            }
            elements(Value::Object(members))
        }
        Value::Either(options) => merge(options.into_iter().map(|option| entry(option, key)).collect()),
        _ => Value::Unknown,
    }
}
