//! What an AppHost computes from catalogs its project declares, statically: an enum's members, the extension
//! properties over them (`service.Name`, often a `switch` over the members) and the tuples they return. The collections
//! built from them are in `collections`.

use super::{Evaluator, Value, merge};
use crate::lexer::Token;
use crate::parse::{Arm, Expr, Item};
use std::collections::HashMap;

/// The members of each enum `items` declare, by the enum's name.
/// An enum the AppHost's project declares: its members, and whether `Enum.GetValues` lists them in that order (none has
/// an explicit value, which would order them by value).
#[derive(Debug, PartialEq)]
pub(super) struct Declared {
    pub members: Vec<String>,
    pub ordered: bool,
}

pub(super) fn collect_enums(items: &[Item], enums: &mut HashMap<String, Declared>) {
    for item in items {
        let Item::Block { head, body } = item else { continue };
        let declared = head.iter().position(|t| t.keyword("enum")).and_then(|at| head.get(at + 1)?.ident());
        match declared {
            Some(name) => {
                let declarations: Vec<&[Token]> = body
                    .iter()
                    .filter_map(|item| match item {
                        Item::Statement(tokens) => Some(tokens),
                        Item::Block { .. } => None,
                    })
                    .flat_map(|tokens| crate::parse::split(tokens, ","))
                    .collect();
                let members = Declared {
                    members: declarations.iter().filter_map(|tokens| member_name(tokens)).collect(),
                    ordered: !declarations.iter().any(|tokens| crate::parse::find(tokens, "=").is_some()),
                };
                // Enums of one name in different namespaces or types: none is known by that name.
                match enums.get(name) {
                    Some(known) if *known != members => {
                        enums.insert(
                            name.to_owned(),
                            Declared {
                                members: Vec::new(),
                                ordered: false,
                            },
                        );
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

impl Evaluator<'_, '_> {
    /// `Service.Api`, when `Service` is an enum the AppHost's project declares with an `Api` member.
    pub(super) fn enum_member(&self, target: &Expr, name: &str) -> Option<Value> {
        let path = crate::constants::dotted(target)?;
        // A variable, even one whose value is unknown, hides a type of its name.
        let root = path.split('.').next()?;
        if !path.starts_with("global::") && self.find(root).is_some() {
            return None;
        }
        let type_name = path.rsplit('.').next()?.trim_start_matches("global::");
        self.enums
            .get(type_name)
            .filter(|declared| declared.members.iter().any(|member| member == name))
            .map(|_| Value::Enum(type_name.to_owned(), name.to_owned()))
    }

    /// `Enum.GetValues<T>()`: each member of `T`.
    pub(super) fn enum_values(&self, target: &Expr, name: &str, generics: &[String]) -> Option<Value> {
        let named = crate::constants::dotted(target).is_some_and(|path| path == "Enum" || path.ends_with(".Enum"));
        if !named || name != "GetValues" {
            return None;
        }
        let type_name = generics.first()?.rsplit('.').next()?;
        // An enum whose members have explicit values lists them by value, which isn't read.
        let declared = self
            .enums
            .get(type_name)
            .filter(|declared| declared.ordered && !declared.members.is_empty())?;
        Some(Value::Object(
            declared
                .members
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
