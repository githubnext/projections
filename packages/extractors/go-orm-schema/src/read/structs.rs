//! Struct type declarations: single and grouped `type` declarations, and each struct field's names, type and tag.

use super::{Field, Struct, closing};
use crate::lex::{Kind, Token};

/// Reads a type declaration starting at `at`, single or grouped, keeping its struct types; returns the index after it.
pub(super) fn types(tokens: &[Token], at: usize, structs: &mut Vec<Struct>) -> usize {
    if tokens.get(at).is_some_and(|token| token.is('(')) {
        let end = closing(tokens, at);
        let mut index = at + 1;
        while index < end.saturating_sub(1) {
            if tokens[index].ident().is_some() {
                index = spec_type(tokens, index, structs);
            } else {
                index += 1;
            }
        }
        return end;
    }
    spec_type(tokens, at, structs)
}

/// One type spec at `at` (`Name struct { … }`); a struct type is kept. Generic types are skipped.
fn spec_type(tokens: &[Token], at: usize, structs: &mut Vec<Struct>) -> usize {
    let Some(name) = tokens.get(at).and_then(Token::ident) else {
        return at + 1;
    };
    let line = tokens[at].line;
    if tokens.get(at + 1).is_some_and(|token| token.is_ident("struct")) && tokens.get(at + 2).is_some_and(|token| token.is('{')) {
        let end = closing(tokens, at + 2);
        structs.push(Struct {
            name: name.to_owned(),
            fields: fields(&tokens[at + 3..end.saturating_sub(1)]),
            line,
        });
        return end;
    }
    // Any other type: to the end of its line, past any braces it opens.
    let mut index = at + 1;
    while index < tokens.len() && tokens[index].kind != Kind::Newline {
        index = if matches!(tokens[index].kind, Kind::Punct('(' | '[' | '{')) {
            closing(tokens, index)
        } else {
            index + 1
        };
    }
    index
}

/// The fields of a struct body: one declaration per line (or `;`), outside nested braces.
fn fields(body: &[Token]) -> Vec<Field> {
    let mut found = Vec::new();
    let mut start = 0;
    let mut index = 0;
    while index <= body.len() {
        let end_of_field = index == body.len() || body[index].kind == Kind::Newline || body[index].is(';');
        if end_of_field {
            if let Some(field) = field(&body[start..index]) {
                found.push(field);
            }
            start = index + 1;
            index += 1;
        } else if matches!(body[index].kind, Kind::Punct('(' | '[' | '{')) {
            index = closing(body, index);
        } else {
            index += 1;
        }
    }
    found
}

/// One field declaration: `A, B Type`, `Name Type`, or an embedded `Type`, `*Type` or `pkg.Type`, each with an
/// optional tag.
fn field(tokens: &[Token]) -> Option<Field> {
    let first = tokens.first()?;
    let (body, tag) = match tokens.last().map(|token| &token.kind) {
        Some(Kind::Str(tag)) if tokens.len() > 1 => (&tokens[..tokens.len() - 1], Some(tag.clone())),
        _ => (tokens, None),
    };
    let embedded = first.is('*') || body.len() == 1 || body.get(1).is_some_and(|token| token.is('.'));
    if embedded {
        return Some(Field {
            names: vec![],
            r#type: type_text(body),
            tag,
            line: first.line,
        });
    }
    let mut names = Vec::new();
    let mut index = 0;
    while let Some(name) = body.get(index).and_then(Token::ident) {
        names.push(name.to_owned());
        if body.get(index + 1).is_some_and(|token| token.is(',')) {
            index += 2;
        } else {
            index += 1;
            break;
        }
    }
    (index < body.len()).then(|| Field {
        names,
        r#type: type_text(&body[index..]),
        tag,
        line: first.line,
    })
}

/// A type as written, its tokens joined, with a space only between two words (`chan int`).
fn type_text(tokens: &[Token]) -> String {
    let mut text = String::new();
    let mut previous_word = false;
    for token in tokens {
        let (piece, word) = match &token.kind {
            Kind::Ident(name) | Kind::Number(name) => (name.clone(), true),
            Kind::Punct(character) => (character.to_string(), false),
            Kind::Str(value) => (format!("{value:?}"), false),
            Kind::Newline => continue,
        };
        if word && previous_word {
            text.push(' ');
        }
        text.push_str(&piece);
        previous_word = word;
    }
    text
}
