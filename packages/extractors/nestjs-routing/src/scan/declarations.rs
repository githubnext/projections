//! What a module declares at its top level that a path may be built from: its `const` declarations, its enums and its
//! exports. Values are kept as written, for [`crate::values`] to read; nothing is evaluated.

use super::ends::{continues, ends_expression};
use super::exports::exports;
use super::{Constant, Enum, Export};
use crate::lexer::{Kind, Token};
use crate::syntax::{closing, split, written};

/// What [`declarations`] finds.
#[derive(Default)]
pub(super) struct Declarations {
    pub constants: Vec<Constant>,
    pub enums: Vec<Enum>,
    pub exports: Vec<Export>,
}

/// The `const` declarations, enums and exports at the top level of `tokens`: inside no bracket, so a function's or a
/// class's own are never read.
pub(super) fn declarations(tokens: &[Token]) -> Declarations {
    let mut found = Declarations::default();
    let mut at = 0;
    while at < tokens.len() {
        let token = &tokens[at];
        let member = at > 0 && (tokens[at - 1].is(".") || tokens[at - 1].is("?."));
        let next = if member {
            None
        } else if token.is_word("const") && !tokens.get(at + 1).is_some_and(|next| next.is_word("enum")) {
            Some(constants(tokens, at + 1, &mut found.constants))
        } else if token.is_word("enum") {
            enumeration(tokens, at, &mut found.enums)
        } else if token.is_word("export") {
            exports(tokens, at, &mut found.exports)
        } else {
            None
        };
        at = match (next, closing(tokens, at)) {
            (Some(next), _) => next.max(at + 1),
            (None, Some(close)) => close + 1,
            (None, None) => at + 1,
        };
    }
    found
}

/// The end of the value at `at` that [`crate::values`] may read (a string, a template literal, or a name or member such
/// as `ApiPath.Rest`), past an `as` type assertion (`'api' as const`), with the end of what it keeps; `None` for any
/// other expression.
fn operand(tokens: &[Token], at: usize) -> Option<(usize, usize)> {
    let first = tokens.get(at)?;
    let mut end = at + 1;
    match first.kind {
        Kind::Str | Kind::Template => {}
        Kind::Ident => {
            while let [dot, name, ..] = &tokens[end.min(tokens.len())..] {
                if !dot.is(".") || name.kind != Kind::Ident {
                    break;
                }
                end += 2;
            }
        }
        _ => return None,
    }
    let kept = end;
    if tokens.get(end).is_some_and(|word| word.is_word("as")) && tokens.get(end + 1).is_some_and(|kind| kind.kind == Kind::Ident) {
        end += 2;
    }
    Some((kept, end))
}

/// Whether a declarator's value ends at `end`: a `,` or `;` follows, nothing does, or a line break the next line
/// doesn't continue.
fn ends(tokens: &[Token], end: usize) -> bool {
    let Some(next) = tokens.get(end) else {
        return true;
    };
    let previous = &tokens[end - 1];
    next.is(",") || next.is(";") || (next.line > previous.line && ends_expression(previous) && !continues(next))
}

/// The declarators of the `const` declaration whose first name is at `at`, each with its value as written when it is
/// one [`operand`] reads; returns where reading stopped. A destructuring pattern declares nothing read.
fn constants(tokens: &[Token], mut at: usize, found: &mut Vec<Constant>) -> usize {
    loop {
        let Some(name) = tokens.get(at).filter(|name| name.kind == Kind::Ident) else {
            return at;
        };
        at += 1;
        if tokens.get(at).is_some_and(|colon| colon.is(":")) {
            at = annotation_end(tokens, at + 1);
        }
        let mut value = None;
        if tokens.get(at).is_some_and(|equals| equals.is("=")) {
            at += 1;
            if let Some((kept, end)) = operand(tokens, at).filter(|(_, end)| ends(tokens, *end)) {
                value = Some(written(&tokens[at..kept]));
                at = end;
            }
        }
        found.push(Constant {
            name: name.text.clone(),
            value,
            line: name.line,
        });
        if !tokens.get(at).is_some_and(|comma| comma.is(",")) {
            return at;
        }
        at += 1;
    }
}

/// Where a type annotation starting at `from` ends: at the `=`, `,` or `;` outside its brackets and type arguments.
fn annotation_end(tokens: &[Token], from: usize) -> usize {
    let mut angle = 0usize;
    let mut at = from;
    while let Some(token) = tokens.get(at) {
        if let Some(close) = closing(tokens, at) {
            at = close + 1;
            continue;
        }
        match token.text.as_str() {
            "<" if token.kind == Kind::Punct => angle += 1,
            ">" if token.kind == Kind::Punct => angle = angle.saturating_sub(1),
            "=" | "," | ";" if token.kind == Kind::Punct && angle == 0 => return at,
            _ => {}
        }
        at += 1;
    }
    at
}

/// The enum declared at `at` (its `enum` keyword), each member with its initializer as written; returns the index past
/// its body.
fn enumeration(tokens: &[Token], at: usize, found: &mut Vec<Enum>) -> Option<usize> {
    let name = tokens.get(at + 1).filter(|name| name.kind == Kind::Ident)?;
    let open = at + 2;
    let close = tokens.get(open).filter(|open| open.is("{")).and_then(|_| closing(tokens, open))?;
    let mut members = Vec::new();
    for part in split(&tokens[open + 1..close], false) {
        let member = match part.first() {
            Some(member) if member.kind == Kind::Ident => member.text.clone(),
            Some(member) if member.kind == Kind::Str => member.value.clone().unwrap_or_default(),
            _ => continue,
        };
        let value = match part {
            [_, equals, value @ ..] if equals.is("=") && !value.is_empty() => Some(written(value)),
            _ => None,
        };
        members.push((member, value));
    }
    found.push(Enum {
        name: name.text.clone(),
        members,
        line: name.line,
    });
    Some(close + 1)
}
