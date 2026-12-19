//! Expressions as a decorator or call takes them: literals the reader can use (strings, numbers, arrays and objects of
//! them) and everything else kept as written, never evaluated.

use crate::constants::MAX_TYPE_ARGUMENT_TOKENS;
use crate::lexer::{Kind, Token};

/// An argument or a value in one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expr {
    /// A string, or a template literal without substitutions.
    Str(String),
    /// A number, as written.
    Number(String),
    Bool(bool),
    Array(Vec<Expr>),
    /// An object literal's properties, by key: a shorthand property's value is its name, a spread's key is `...`.
    Object(Vec<(String, Expr)>),
    /// Anything else (a name, a member, a call, a template literal with substitutions), as written.
    Other(String),
}

impl Expr {
    /// The string it is, if it is one.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Expr::Str(text) => Some(text),
            _ => None,
        }
    }

    /// The value of the object property `key`: `Ok(None)` when the object literal has none, and an error, the spread
    /// (`...options`) or the expression as written, when it can't be told. JavaScript keeps a key's last value, so a
    /// spread after the key, or anywhere when the literal doesn't name the key, may set it; and an expression that
    /// isn't an object literal may have any property.
    pub fn property(&self, key: &str) -> Result<Option<&Expr>, String> {
        let Expr::Object(properties) = self else {
            return Err(self.written());
        };
        let mut found = Ok(None);
        for (name, value) in properties {
            if name == key {
                found = Ok(Some(value));
            } else if name == "..." {
                found = Err(format!("...{}", value.written()));
            }
        }
        found
    }

    /// It as written, with strings in single quotes and one space where the source had any.
    pub fn written(&self) -> String {
        match self {
            Expr::Str(text) => format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'")),
            Expr::Number(text) | Expr::Other(text) => text.clone(),
            Expr::Bool(value) => value.to_string(),
            Expr::Array(items) => format!("[{}]", items.iter().map(Expr::written).collect::<Vec<_>>().join(", ")),
            Expr::Object(properties) if properties.is_empty() => "{}".to_owned(),
            Expr::Object(properties) => {
                let properties: Vec<String> = properties.iter().map(|(key, value)| property(key, value)).collect();
                format!("{{ {} }}", properties.join(", "))
            }
        }
    }
}

fn property(key: &str, value: &Expr) -> String {
    match (key, value) {
        ("...", value) => format!("...{}", value.written()),
        (key, Expr::Other(text)) if key == text => key.to_owned(),
        (key, value) => format!("{key}: {}", value.written()),
    }
}

/// `tokens` as written: their text, with one space where the source had whitespace or a comment between two.
pub fn written(tokens: &[Token]) -> String {
    let mut text = String::new();
    for (index, token) in tokens.iter().enumerate() {
        if index > 0 && token.spaced {
            text.push(' ');
        }
        text.push_str(&token.text);
    }
    text
}

/// The index of the token that closes the bracket opened at `open` (`(`, `[` or `{`), when it is in `tokens`: the
/// tokenizer matched the brackets, so this never searches.
pub fn closing(tokens: &[Token], open: usize) -> Option<usize> {
    let close = open + tokens.get(open)?.closer?;
    (close < tokens.len()).then_some(close)
}

/// The index past the type arguments `<…>` at `open`, or `open` when there are none there: a `<` that nothing closes
/// within [`MAX_TYPE_ARGUMENT_TOKENS`] tokens, or before a `;`, is a comparison.
pub fn skip_angles(tokens: &[Token], open: usize) -> usize {
    if !tokens.get(open).is_some_and(|token| token.is("<")) {
        return open;
    }
    let mut depth = 0usize;
    let mut index = open;
    while index < tokens.len().min(open + MAX_TYPE_ARGUMENT_TOKENS) {
        let token = &tokens[index];
        if token.is("<") {
            depth += 1;
        } else if token.is(">") {
            depth -= 1;
            if depth == 0 {
                return index + 1;
            }
        } else if token.is(";") {
            return open;
        } else if let Some(close) = closing(tokens, index) {
            index = close;
        }
        index += 1;
    }
    open
}

/// `tokens` split at their top-level commas, an empty last part (a trailing comma) left out; type arguments `<…>`
/// count as nesting when `angles` is set, as they do in parameter lists.
pub fn split(tokens: &[Token], angles: bool) -> Vec<&[Token]> {
    let mut parts = Vec::new();
    let (mut depth, mut angle, mut start) = (0usize, 0usize, 0usize);
    for (index, token) in tokens.iter().enumerate() {
        if token.kind != Kind::Punct {
            continue;
        }
        match token.text.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth = depth.saturating_sub(1),
            "<" if angles => angle += 1,
            ">" if angles => angle = angle.saturating_sub(1),
            "," if depth == 0 && angle == 0 => {
                parts.push(&tokens[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    if start < tokens.len() {
        parts.push(&tokens[start..]);
    }
    parts
}

/// The arguments a call's or decorator's parentheses hold.
pub fn arguments(tokens: &[Token]) -> Vec<Expr> {
    split(tokens, false).into_iter().map(expression).collect()
}

/// The expression `tokens` hold.
pub fn expression(tokens: &[Token]) -> Expr {
    let other = || Expr::Other(written(tokens));
    let (Some(first), Some(last)) = (tokens.first(), tokens.last()) else {
        return Expr::Other(String::new());
    };
    match (tokens.len(), first.kind) {
        (1, Kind::Str | Kind::Template) => first.value.clone().map_or_else(other, Expr::Str),
        (1, Kind::Number) => Expr::Number(first.text.clone()),
        (1, Kind::Ident) if matches!(first.text.as_str(), "true" | "false") => Expr::Bool(first.text == "true"),
        (2, Kind::Punct) if first.is("-") && last.kind == Kind::Number => Expr::Number(written(tokens)),
        _ if first.is("[") && closing(tokens, 0) == Some(tokens.len() - 1) => Expr::Array(arguments(&tokens[1..tokens.len() - 1])),
        _ if first.is("{") && closing(tokens, 0) == Some(tokens.len() - 1) => object(&tokens[1..tokens.len() - 1]),
        _ => other(),
    }
}

/// An object literal's properties; one that isn't `key: value`, shorthand or a spread (a method) makes the whole
/// literal kept as written.
fn object(tokens: &[Token]) -> Expr {
    let mut properties = Vec::new();
    for part in split(tokens, false) {
        let key = match part {
            [spread, rest @ ..] if spread.is("...") => {
                properties.push(("...".to_owned(), expression(rest)));
                continue;
            }
            [name] if name.kind == Kind::Ident => {
                properties.push((name.text.clone(), Expr::Other(name.text.clone())));
                continue;
            }
            [name, colon, ..] if colon.is(":") => match name.kind {
                Kind::Ident | Kind::Number => name.text.clone(),
                Kind::Str => name.value.clone().unwrap_or_default(),
                _ => return Expr::Other(format!("{{ {} }}", written(tokens))),
            },
            _ => return Expr::Other(format!("{{ {} }}", written(tokens))),
        };
        properties.push((key, expression(&part[2..])));
    }
    Expr::Object(properties)
}
