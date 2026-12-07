//! What an AppHost computes from catalogs its project declares, statically: an enum's members, the extension
//! properties over them (`service.Name`, often a `switch` over the members), tuples, dictionaries keyed by them, and
//! the lambdas LINQ calls such as `Enum.GetValues<T>().ToDictionary(…)` run for each element.

use super::objects::elements;
use super::{Evaluator, Frame, MAX_DEPTH, Value, merge};
use crate::lexer::Token;
use crate::parse::{Arg, Arm, Expr, Item, LambdaBody};
use std::collections::HashMap;

/// The members of each enum `items` declare, by the enum's name.
pub(super) fn collect_enums(items: &[Item], enums: &mut HashMap<String, Vec<String>>) {
    for item in items {
        let Item::Block { head, body } = item else { continue };
        let declared = head.iter().position(|t| t.keyword("enum")).and_then(|at| head.get(at + 1)?.ident());
        match declared {
            Some(name) => {
                let members = body
                    .iter()
                    .filter_map(|item| match item {
                        Item::Statement(tokens) => Some(tokens),
                        Item::Block { .. } => None,
                    })
                    .flat_map(|tokens| crate::parse::split(tokens, ","))
                    .filter_map(member_name)
                    .collect();
                // Enums of one name in different namespaces or types: none is known by that name.
                match enums.get(name) {
                    Some(known) if *known != members => {
                        enums.insert(name.to_owned(), Vec::new());
                    }
                    Some(_) => {}
                    None => {
                        enums.insert(name.to_owned(), members);
                    }
                }
            }
            None => collect_enums(body, enums),
        }
    }
}

/// An enum member's name, after its attributes (`[Description("…")] Api = 1`).
fn member_name(tokens: &[Token]) -> Option<String> {
    let mut index = 0;
    while tokens.get(index).is_some_and(|t| t.is("[")) {
        index = crate::parse::closing(tokens, index)? + 1;
    }
    tokens.get(index)?.ident().map(str::to_owned)
}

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
    /// `Service.Api`, when `Service` is an enum the AppHost's project declares with an `Api` member.
    pub(super) fn enum_member(&self, target: &Expr, name: &str) -> Option<Value> {
        let path = crate::constants::dotted(target)?;
        let type_name = path.rsplit('.').next()?.trim_start_matches("global::");
        self.enums
            .get(type_name)
            .filter(|members| members.iter().any(|member| member == name))
            .map(|_| Value::Enum(type_name.to_owned(), name.to_owned()))
    }

    /// `Enum.GetValues<T>()`: each member of `T`.
    pub(super) fn enum_values(&self, target: &Expr, name: &str, generics: &[String]) -> Option<Value> {
        let named = crate::constants::dotted(target).is_some_and(|path| path == "Enum" || path.ends_with(".Enum"));
        if !named || name != "GetValues" {
            return None;
        }
        let type_name = generics.first()?.rsplit('.').next()?;
        let members = self.enums.get(type_name).filter(|members| !members.is_empty())?;
        Some(Value::Object(
            members
                .iter()
                .map(|member| (None, Value::Enum(type_name.to_owned(), member.clone())))
                .collect(),
        ))
    }

    /// An extension property the AppHost's project declares on what `receiver` is (`service.Name` on an enum member, or
    /// on a resource builder), read with its receiver bound.
    pub(super) fn property(&mut self, receiver: &Value, name: &str) -> Option<Value> {
        if let Value::Either(options) = receiver {
            let values: Vec<Value> = options.iter().map(|option| self.property(option, name)).collect::<Option<_>>()?;
            return Some(merge(values));
        }
        let mut found = self.methods.iter().enumerate().filter(|(_, method)| {
            method.property
                && method.name == name
                && method
                    .parameters
                    .first()
                    .is_some_and(|parameter| parameter.receiver && receives(&parameter.type_text, receiver))
        });
        let (index, _) = found.next()?;
        // Several that may be its (on resource builders of different types): which isn't known.
        if found.next().is_some() {
            return None;
        }
        let line = self.line;
        Some(self.inline(index, Some(receiver.clone()), &[], Vec::new(), &[], line))
    }

    /// `subject switch { … }`: the value of the arm the subject's constant matches, else (a subject or a pattern that
    /// isn't constant) any arm's, conditionally.
    pub(super) fn switch(&mut self, subject: &Expr, arms: &[Arm]) -> Value {
        let subject = self.eval(subject);
        let options = match &subject {
            Value::Either(options) => options.clone(),
            other => vec![other.clone()],
        };
        let mut chosen: Vec<&Arm> = Vec::new();
        for option in &options {
            if !matches!(option, Value::Enum(..) | Value::Str(_)) {
                return self.every_arm(arms);
            }
            let mut found = None;
            for arm in arms {
                if arm.undecided {
                    return self.every_arm(arms);
                }
                let matched = match &arm.pattern {
                    None => true,
                    Some(pattern) => {
                        let value = self.eval(pattern);
                        if value == Value::Unknown {
                            return self.every_arm(arms);
                        }
                        value == *option
                    }
                };
                if matched {
                    found = Some(arm);
                    break;
                }
            }
            // No arm matches: C# throws, and nothing is added.
            chosen.extend(found);
        }
        let alternatives = usize::from(chosen.len() > 1);
        self.conditional += alternatives;
        let values = chosen.into_iter().map(|arm| self.eval(&arm.value)).collect();
        self.conditional -= alternatives;
        merge(values)
    }

    fn every_arm(&mut self, arms: &[Arm]) -> Value {
        self.conditional += 1;
        // A guard is read for what it calls.
        for arm in arms.iter().filter(|arm| arm.undecided) {
            if let Some(pattern) = &arm.pattern {
                self.eval(pattern);
            }
        }
        let values = arms.iter().map(|arm| self.eval(&arm.value)).collect();
        self.conditional -= 1;
        merge(values)
    }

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
        let named = match &key {
            Value::Enum(_, member) | Value::Str(member) => Some(member.clone()),
            _ => None,
        };
        entry(target, named.as_deref())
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
        let elements: Vec<Value> = members.iter().map(|(_, value)| value.clone()).collect();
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
            "Select" => Value::Object(
                results
                    .into_iter()
                    .map(|mut values| (None, values.pop().unwrap_or(Value::Unknown)))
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
                        let key = match key {
                            Value::Enum(_, member) | Value::Str(member) => Some(member),
                            _ => None,
                        };
                        (key, value)
                    })
                    .collect(),
            ),
            "ForEach" => Value::Unknown,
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
            ..Frame::default()
        };
        for (index, parameter) in parameters.iter().enumerate() {
            frame
                .locals
                .insert(parameter.clone(), arguments.get(index).cloned().unwrap_or(Value::Unknown));
        }
        self.frames.push(frame);
        let result = match body {
            LambdaBody::Expression(expr) => Some(self.eval(expr)),
            LambdaBody::Block(items) => self.items(items),
        };
        let frame = self.frames.pop().unwrap_or_default();
        self.conditional -= frame.diverged;
        self.conditional -= usize::from(conditional);
        let mut returns = frame.returns;
        returns.extend(result);
        merge(returns)
    }
}

/// Whether a receiver parameter of type `type_text` takes `value`: an enum member of that enum, or a resource (or a
/// part of one) for a resource builder.
fn receives(type_text: &str, value: &Value) -> bool {
    let simple = type_text.trim_end_matches('?').rsplit('.').next().unwrap_or(type_text);
    match value {
        Value::Enum(type_name, _) => simple == type_name,
        Value::Resource(_) | Value::Part(..) => type_text.contains("IResourceBuilder"),
        _ => false,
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

/// A tuple's elements named as the tuple type a property returns names them (`(string Name, bool SendsMail)`).
pub(super) fn named(value: Value, names: &[String]) -> Value {
    match value {
        Value::Object(members) if members.iter().all(|(name, _)| name.is_none()) && members.len() == names.len() => Value::Object(
            names
                .iter()
                .cloned()
                .map(Some)
                .zip(members.into_iter().map(|(_, value)| value))
                .collect(),
        ),
        Value::Either(options) => Value::Either(options.into_iter().map(|option| named(option, names)).collect()),
        other => other,
    }
}
