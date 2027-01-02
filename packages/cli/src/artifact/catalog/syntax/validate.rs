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

/// A declaration: `.local` (`local`) or `.input`, the variable it declares, and its expression.
pub(super) struct Declaration {
    pub local: bool,
    pub name: String,
    pub value: Expression,
}

/// A message as `validate` reads it: its declarations, what `.match` selects on, and each variant's keys (`None`
/// for `*`). A message without `.match` has no selectors and no variants.
pub(super) struct Message {
    pub declarations: Vec<Declaration>,
    pub selectors: Vec<String>,
    pub variants: Vec<Vec<Option<String>>>,
}

/// `messageformat`'s `validate`: the data model's errors, in the order it finds them.
pub(super) fn validate(message: &Message) -> Parsed<()> {
    let error = |kind| Err(SyntaxError { kind, at: 0 });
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
            return error("duplicate-declaration");
        }
    }
    if message.selectors.iter().any(|selector| !annotated.contains(selector)) {
        return error("missing-selector-annotation");
    }
    let mut variants = HashSet::new();
    for keys in &message.variants {
        if keys.len() != message.selectors.len() {
            return error("key-mismatch");
        }
        if !variants.insert(keys) {
            return error("duplicate-variant");
        }
    }
    let fallback = message.variants.iter().any(|keys| keys.iter().all(Option::is_none));
    if !message.selectors.is_empty() && !fallback {
        return error("missing-fallback");
    }
    Ok(())
}
