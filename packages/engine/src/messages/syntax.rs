//! A message's MessageFormat 2 source read into its parts: `.input` declarations, `.match` selectors and their
//! variants, or one pattern for a simple message.

use super::cursor::Cursor;

/// One piece of a pattern.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Part {
    Text(String),
    Expression(Expression),
    /// Markup's start, `{#code}`, by name.
    Open(String),
    /// Markup's end, `{/code}`, by name.
    Close(String),
}

/// `{$name :function option=value}`: a variable, and the function that formats it, if any.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Expression {
    pub variable: String,
    pub function: Option<Function>,
}

/// A function and its options, each a literal.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Function {
    pub name: String,
    pub options: Vec<(String, String)>,
}

/// One variant of a `.match`: a key for each selector (`None` for `*`), and its pattern.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Variant {
    pub keys: Vec<Option<String>>,
    pub pattern: Vec<Part>,
}

/// A parsed message: what `.input` declares, what `.match` selects on, and its variants; a simple message is one
/// variant without keys.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Source {
    pub inputs: Vec<Expression>,
    pub selectors: Vec<String>,
    pub variants: Vec<Variant>,
}

/// Reads `source`, a message in the subset of MessageFormat 2 this module formats.
pub(super) fn parse(source: &str) -> Result<Source, String> {
    let mut cursor = Cursor::new(source);
    cursor.skip_space();
    if !cursor.at(".") && !cursor.at("{{") {
        let pattern = Cursor::new(source).pattern(false)?;
        return Ok(Source {
            inputs: Vec::new(),
            selectors: Vec::new(),
            variants: vec![Variant { keys: Vec::new(), pattern }],
        });
    }
    let mut inputs = Vec::new();
    loop {
        cursor.skip_space();
        if cursor.eat(".input") {
            inputs.push(cursor.declaration()?);
        } else if cursor.eat(".match") {
            return matched(&mut cursor, inputs);
        } else if cursor.eat("{{") {
            let pattern = cursor.pattern(true)?;
            cursor.finish()?;
            return Ok(Source {
                inputs,
                selectors: Vec::new(),
                variants: vec![Variant { keys: Vec::new(), pattern }],
            });
        } else {
            return Err(cursor.error("expected `.input`, `.match` or a quoted pattern"));
        }
    }
}

/// The rest of a message after `.match`: its selectors, each declared by an `.input` with a function, as MF2
/// requires, then its variants, one of them all `*`.
fn matched(cursor: &mut Cursor, inputs: Vec<Expression>) -> Result<Source, String> {
    let mut selectors = Vec::new();
    loop {
        cursor.skip_space();
        if !cursor.eat("$") {
            break;
        }
        let name = cursor.name()?;
        if !inputs.iter().any(|input| input.variable == name && input.function.is_some()) {
            return Err(format!("the selector `${name}` isn't declared by an `.input` with a function"));
        }
        selectors.push(name);
    }
    if selectors.is_empty() {
        return Err(cursor.error("`.match` names no selector"));
    }
    let mut variants: Vec<Variant> = Vec::new();
    while !cursor.done() {
        let variant = cursor.variant(selectors.len())?;
        if variants.iter().any(|known| known.keys == variant.keys) {
            return Err(format!("two variants have the keys {:?}", variant.keys));
        }
        variants.push(variant);
        cursor.skip_space();
    }
    if !variants.iter().any(|variant| variant.keys.iter().all(Option::is_none)) {
        return Err("no variant has only `*` keys".to_owned());
    }
    Ok(Source {
        inputs,
        selectors,
        variants,
    })
}
