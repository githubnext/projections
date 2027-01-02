//! A message's data model, as `messageformat` reads it, and its `validate`.

use std::collections::HashSet;

use super::{Parsed, SyntaxError};

/// A value: a variable, by name, or a literal.
pub(super) enum Value {
    Variable(String),
    Literal,
}

/// An expression: its argument, whether it calls a function, and the variables its options name.
pub(super) struct Expression {
    pub arg: Option<Value>,
    pub function: bool,
    pub option_variables: Vec<String>,
}

/// A declaration: `.local` (`local`) or `.input`, the variable it declares, and its expression, starting at `at`.
pub(super) struct Declaration {
    pub at: usize,
    pub local: bool,
    pub name: String,
    pub value: Expression,
}

/// A variable `.match` selects on, by name, at `at`.
pub(super) struct Selector {
    pub at: usize,
    pub name: String,
}

/// A variant of `.match`, starting at `at`: its keys, `None` for `*`.
pub(super) struct Variant {
    pub at: usize,
    pub keys: Vec<Option<String>>,
}

/// A message as `validate` reads it: its declarations, what `.match` selects on, and its variants. A message without
/// `.match` has no selectors and no variants.
pub(super) struct Message {
    pub declarations: Vec<Declaration>,
    pub selectors: Vec<Selector>,
    pub variants: Vec<Variant>,
}

/// `messageformat`'s `validate`: the data model's errors, in the order it finds them, each where its node starts.
pub(super) fn validate(message: &Message) -> Parsed<()> {
    let error = |kind, at| Err(SyntaxError { kind, at });
    let mut annotated = HashSet::new();
    let mut declared = HashSet::new();
    for declaration in &message.declarations {
        let value = &declaration.value;
        let arg = match &value.arg {
            Some(Value::Variable(name)) => Some(name),
            _ => None,
        };
        if value.function || (declaration.local && arg.is_some_and(|name| annotated.contains(name))) {
            annotated.insert(declaration.name.clone());
        }
        // A `.local`'s argument is declared by its use; an `.input`'s is what it declares.
        if let Some(name) = arg.filter(|_| declaration.local) {
            declared.insert(name.clone());
        }
        declared.extend(value.option_variables.iter().cloned());
        if !declared.insert(declaration.name.clone()) {
            return error("duplicate-declaration", declaration.at);
        }
    }
    if let Some(selector) = message.selectors.iter().find(|selector| !annotated.contains(&selector.name)) {
        return error("missing-selector-annotation", selector.at);
    }
    let mut keys = HashSet::new();
    for variant in &message.variants {
        if variant.keys.len() != message.selectors.len() {
            return error("key-mismatch", variant.at);
        } else if !keys.insert(&variant.keys) {
            return error("duplicate-variant", variant.at);
        }
    }
    let fallback = message.variants.iter().any(|variant| variant.keys.iter().all(Option::is_none));
    // Where `messageformat` reports a missing fallback: at the last variant, or the last selector when there is none.
    let last = message.variants.last().map(|variant| variant.at);
    match message.selectors.last() {
        Some(selector) if !fallback => error("missing-fallback", last.unwrap_or(selector.at)),
        _ => Ok(()),
    }
}
