//! A module's top-level functions, and what the simplest of them return.

use super::lex::{self, Kind, Line};
use super::parser::Parser;
use super::{Expr, Function, Module};

impl Module {
    /// What a call to `name` with no arguments at line `line` returns, when
    /// that is certain: the module defines `name` once, before `line`, as a
    /// function that only returns an expression, and nothing else binds or
    /// changes the name.
    pub fn returned(&self, name: &str, line: usize) -> Option<&Expr> {
        let mut defined = self.functions.iter().filter(|function| function.name == name);
        let function = defined.next()?;
        let rebound = defined.next().is_some()
            || self.imports.contains_key(name)
            || self.assignments.iter().any(|(key, ..)| key == name)
            || self.changes.iter().any(|(key, _)| key == name)
            || self.classes.iter().any(|class| class.name == name);
        if rebound || function.line >= line {
            return None;
        }
        function.returns.as_ref()
    }
}

/// The function a `def` line declares, with what it returns when its body
/// (`None` for a decorated function) is that simple.
pub(super) fn function(header: &Line, body: Option<&[Line]>, source: &str, path: &str) -> Option<Function> {
    let name = header.tokens.get(1).filter(|t| t.kind == Kind::Name)?;
    Some(Function {
        name: name.text.clone(),
        line: header.tokens[0].line,
        returns: body.and_then(|body| returned(header, body, source, path)),
    })
}

/// The call a function returns, when it takes no parameters and its whole
/// body (a docstring aside) is one `return` of a call the parser reads.
fn returned(header: &Line, body: &[Line], source: &str, path: &str) -> Option<Expr> {
    let tokens = &header.tokens;
    let op = |index: usize, text: &str| tokens.get(index).is_some_and(|t| t.kind == Kind::Op && t.text == text);
    if !(op(2, "(") && op(3, ")")) {
        return None;
    }
    // The colon that ends the header, after any return annotation.
    let mut depth = 0usize;
    let mut colon = None;
    for (index, token) in tokens.iter().enumerate().skip(4) {
        if token.kind != Kind::Op {
            continue;
        }
        match token.text.as_str() {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth = depth.saturating_sub(1),
            ":" if depth == 0 => {
                colon = Some(index);
                break;
            }
            _ => {}
        }
    }
    let inline = &tokens[colon? + 1..];
    let statements: Vec<&[lex::Token]> = if inline.is_empty() {
        body.iter().map(|line| line.tokens.as_slice()).collect()
    } else {
        vec![inline]
    };
    let is_docstring = |statement: &[lex::Token]| {
        matches!(
            statement,
            [lex::Token {
                kind: Kind::Str { .. },
                ..
            }]
        )
    };
    let statement = match statements.as_slice() {
        [statement] => *statement,
        [docstring, statement] if is_docstring(docstring) => *statement,
        _ => return None,
    };
    let (keyword, value) = statement.split_first()?;
    if keyword.kind != Kind::Name || keyword.text != "return" || value.is_empty() {
        return None;
    }
    let mut parser = Parser {
        tokens: value,
        position: 0,
        source,
        path,
    };
    // Only a call inlines as a field or operation; anything else (a name, an
    // expression kept as its text) leaves the helper's call to stand as it is.
    match parser.expression().ok()? {
        call @ Expr::Call(_) if parser.position == value.len() => Some(call),
        _ => None,
    }
}
