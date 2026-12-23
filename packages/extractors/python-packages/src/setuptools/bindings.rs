//! Which names `setup.py` binds where, read from its tokens without running it: enough to read a requirements list it
//! binds to a module-level name once (`requires = [...]`, then `setup(install_requires=requires)`), and to tell when
//! anything else may change what that name holds.

use super::setup_py::{Literal, literal};
use super::tokens::{Spanned, Token};

/// The literal a module-level `name` is bound to, when the module binds it exactly once, at its top level, to a literal
/// alone (`REQUIRES = [...]`), and nothing changes it after: `None` when anything else binds or may change it (another
/// assignment, `+=`, `.append`, an assignment under `if`, a loop, an import, a function's parameter).
pub(super) fn bound_once(tokens: &[Spanned], name: &str) -> Option<Literal> {
    let mut bindings = statements(tokens).into_iter().filter(|statement| binds(statement, name));
    let statement = bindings.next()?;
    if bindings.next().is_some() || statement[0].indent != 0 {
        return None;
    }
    match statement {
        [target, equals, value @ ..] if target.token == Token::Name(name.into()) && equals.token == Token::op("=") => literal(value),
        _ => None,
    }
}

/// The module's statements: its logical lines, a new one at each line a bracket or a backslash doesn't continue, split
/// at `;`.
fn statements(tokens: &[Spanned]) -> Vec<&[Spanned]> {
    let mut statements = vec![];
    let (mut depth, mut start) = (0usize, 0);
    for (at, spanned) in tokens.iter().enumerate() {
        if spanned.starts && depth == 0 {
            statements.push(&tokens[start..at]);
            start = at;
        }
        match &spanned.token {
            Token::Op(op) if matches!(op.as_str(), "(" | "[" | "{") => depth += 1,
            Token::Op(op) if matches!(op.as_str(), ")" | "]" | "}") => depth = depth.saturating_sub(1),
            Token::Op(op) if op == ";" && depth == 0 => {
                statements.push(&tokens[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    statements.push(&tokens[start..]);
    statements.retain(|statement| !statement.is_empty());
    statements
}

/// The operators that rebind a name before them (`+=`, `:=`), and those that do followed by `=` (`//=`, `**=`).
const REBINDING: [&str; 9] = ["+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", ":="];
const REBINDING_BEFORE_EQUALS: [&str; 5] = ["//", "**", "<<", ">>", "@"];
/// The keywords that bind the name after them, or that start a statement binding the names in it.
const BINDING_BEFORE: [&str; 7] = ["for", "as", "def", "class", "global", "nonlocal", "del"];
const BINDING_STATEMENTS: [&str; 5] = ["import", "from", "def", "async", "class"];

/// Whether `statement` binds `name`, or may change what it is bound to: it assigns to it (alone, in a tuple, or with an
/// augmented assignment), uses one of its attributes or items (`.append`, `[0] =`), or names it after a keyword that
/// binds it, or in an import or a definition.
fn binds(statement: &[Spanned], name: &str) -> bool {
    let named = |spanned: &Spanned| spanned.token == Token::Name(name.into());
    if !statement.iter().any(named) {
        return false;
    }
    if statement[0]
        .token
        .as_name()
        .is_some_and(|keyword| BINDING_STATEMENTS.contains(&keyword))
    {
        return true;
    }
    let mut depth = 0usize;
    let mut assigned = None;
    for (at, spanned) in statement.iter().enumerate() {
        match &spanned.token {
            Token::Op(op) if matches!(op.as_str(), "(" | "[" | "{") => depth += 1,
            Token::Op(op) if matches!(op.as_str(), ")" | "]" | "}") => depth = depth.saturating_sub(1),
            Token::Op(op) if op == "=" && depth == 0 => assigned = Some(at),
            _ => {}
        }
    }
    if assigned.is_some_and(|last| statement[..last].iter().any(named)) {
        return true;
    }
    statement.iter().enumerate().filter(|(_, spanned)| named(spanned)).any(|(at, _)| {
        let next = statement.get(at + 1).and_then(|spanned| spanned.token.as_op());
        let after = statement.get(at + 2).and_then(|spanned| spanned.token.as_op());
        let keyword = at.checked_sub(1).and_then(|before| statement[before].token.as_name());
        next.is_some_and(|op| matches!(op, "." | "[") || REBINDING.contains(&op))
            || (next.is_some_and(|op| REBINDING_BEFORE_EQUALS.contains(&op)) && after == Some("="))
            || keyword.is_some_and(|keyword| BINDING_BEFORE.contains(&keyword))
    })
}
