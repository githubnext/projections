//! What a module declares at its top level that a path may be built from: its `const` declarations, its enums and its
//! exports. Values are kept as written, for [`crate::values`] to read; nothing is evaluated.

use super::ends::{continues, ends_expression};
use super::enums::enumeration;
use super::exports::exports;
use super::{Constant, Enum, Export};
use crate::lexer::{Kind, Token};
use crate::syntax::{closing, written};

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
            Some(constants(tokens, at + 1, exported(tokens, at), &mut found.constants))
        } else if token.is_word("enum") {
            enumeration(tokens, at, exported(tokens, at), &mut found.enums)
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

/// Whether the declaration whose keyword is at `at` (`const`, `enum`) is exported: `export` before it, past `declare`
/// and a `const enum`'s `const`.
fn exported(tokens: &[Token], at: usize) -> bool {
    let mut before = at;
    while before > 0 && (tokens[before - 1].is_word("declare") || tokens[before - 1].is_word("const")) {
        before -= 1;
    }
    before > 0 && tokens[before - 1].is_word("export")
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
/// one [`operand`] reads (`exported` when the declaration is); returns where reading stopped. A destructuring pattern
/// declares nothing read.
fn constants(tokens: &[Token], mut at: usize, exported: bool, found: &mut Vec<Constant>) -> usize {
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
            match operand(tokens, at).filter(|(_, end)| ends(tokens, *end)) {
                Some((kept, end)) => {
                    value = Some(written(&tokens[at..kept]));
                    at = end;
                }
                None => at = declarator_end(tokens, at),
            }
        }
        found.push(Constant {
            name: name.text.clone(),
            value,
            exported,
            line: name.line,
        });
        if !tokens.get(at).is_some_and(|comma| comma.is(",")) {
            return at;
        }
        at += 1;
    }
}

/// Where a value that starts at `from` ends: at a `,` or `;` outside its brackets, or a line break where the statement
/// can't go on.
fn declarator_end(tokens: &[Token], from: usize) -> usize {
    let mut at = from;
    loop {
        at = closing(tokens, at).map_or(at + 1, |close| close + 1);
        if at >= tokens.len() || ends(tokens, at) {
            return at;
        }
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
