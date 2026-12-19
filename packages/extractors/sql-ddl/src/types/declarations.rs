//! What the files' text declares, read past comments, strings and procedural bodies: [`declarations`].

use super::tokens::{Token, tokenize};
use crate::constants::MULTIRANGE_BASE_BYTES;
use std::collections::BTreeSet;

/// What the files' text declares, wherever it is (a `DO` block's or a function's body included), lower-cased and
/// without their schema, with or without `OR REPLACE` and `IF NOT EXISTS`: the types `CREATE TYPE` and `CREATE DOMAIN`
/// name, the tables and views `CREATE TABLE` and `CREATE VIEW` name (PostgreSQL's row types, also of tables the
/// extraction leaves out), each with the names `ALTER ... RENAME TO` gives it, and the extensions `CREATE EXTENSION`
/// names. Comments are passed over. A string literal's and a dollar-quoted body's text is read for types too, as
/// dynamic SQL (`EXECUTE 'CREATE TYPE ...'`) may create one: such text can only keep a type from being reported, never
/// report one, which is the side this check errs on. It isn't read for extensions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Declarations {
    pub types: BTreeSet<String>,
    pub relations: BTreeSet<String>,
    pub extensions: BTreeSet<String>,
}

/// Words between `CREATE` and `TABLE` or `VIEW`: `CREATE TEMPORARY TABLE`, `CREATE MATERIALIZED VIEW`.
const RELATION_MODIFIERS: [&str; 8] = [
    "temp",
    "temporary",
    "unlogged",
    "materialized",
    "global",
    "local",
    "recursive",
    "foreign",
];

/// The [`Declarations`] in `sources`' text.
pub fn declarations<'a>(sources: impl IntoIterator<Item = &'a str>) -> Declarations {
    let mut found = Declarations::default();
    for source in sources {
        let mut tokens = Vec::new();
        tokenize(source, false, 0, &mut tokens);
        let keyword = |at: usize, word: &str| matches!(tokens.get(at), Some(Token::Word(w, _)) if w.eq_ignore_ascii_case(word));
        for at in 0..tokens.len() {
            // `multirange_type_name = name`, among a range type's options, names its multirange type.
            if keyword(at, "multirange_type_name") && matches!(tokens.get(at + 1), Some(Token::Other)) {
                if let Some(name) = qualified_last(&tokens, at + 2) {
                    found.types.insert(name.to_ascii_lowercase());
                }
                continue;
            }
            // `ALTER TYPE|DOMAIN|TABLE|VIEW name RENAME TO new`: the new name is declared too.
            if let Some((relation, renamed)) = rename(&tokens, at) {
                let into = if relation { &mut found.relations } else { &mut found.types };
                into.insert(renamed);
                continue;
            }
            if !keyword(at, "create") {
                continue;
            }
            let literal = matches!(tokens[at], Token::Word(_, true));
            let mut next = at + 1;
            if keyword(next, "or") && keyword(next + 1, "replace") {
                next += 2;
            }
            while RELATION_MODIFIERS.iter().any(|modifier| keyword(next, modifier)) {
                next += 1;
            }
            let into = if keyword(next, "type") || keyword(next, "domain") {
                &mut found.types
            } else if keyword(next, "table") || keyword(next, "view") {
                &mut found.relations
            } else if keyword(next, "extension") && !literal {
                &mut found.extensions
            } else {
                continue;
            };
            let declares_type = keyword(next, "type");
            next += 1;
            if keyword(next, "if") && keyword(next + 1, "not") && keyword(next + 2, "exists") {
                next += 3;
            }
            let Some(name) = qualified_last(&tokens, next).map(str::to_ascii_lowercase) else {
                continue;
            };
            // A range type brings a multirange type: `floatrange`'s is `floatmultirange`, `ts_span`'s `ts_span_multirange`.
            if declares_type && range_after(&tokens, next) {
                into.insert(multirange_of(&name));
            }
            into.insert(name);
        }
    }
    found
}

/// The name `ALTER TYPE|DOMAIN|TABLE|VIEW name RENAME TO new` at `tokens[at]` gives, lower-cased, and whether it is a
/// table's or a view's.
fn rename(tokens: &[Token<'_>], at: usize) -> Option<(bool, String)> {
    let keyword = |at: usize, word: &str| matches!(tokens.get(at), Some(Token::Word(w, _)) if w.eq_ignore_ascii_case(word));
    if !keyword(at, "alter") {
        return None;
    }
    let mut next = at + 1;
    while RELATION_MODIFIERS.iter().any(|modifier| keyword(next, modifier)) {
        next += 1;
    }
    let relation = keyword(next, "table") || keyword(next, "view");
    if !relation && !keyword(next, "type") && !keyword(next, "domain") {
        return None;
    }
    let mut name = next + 1;
    if keyword(name, "if") && keyword(name + 1, "exists") {
        name += 2;
    }
    while matches!(
        (tokens.get(name + 1), tokens.get(name + 2)),
        (Some(Token::Dot), Some(Token::Word(..)))
    ) {
        name += 2;
    }
    if !(keyword(name + 1, "rename") && keyword(name + 2, "to")) {
        return None;
    }
    qualified_last(tokens, name + 3).map(|renamed| (relation, renamed.to_ascii_lowercase()))
}

/// Whether the type declared at `tokens[at]` is a range type: `AS RANGE` follows its name.
fn range_after(tokens: &[Token<'_>], at: usize) -> bool {
    let word = |at: usize, word: &str| matches!(tokens.get(at), Some(Token::Word(w, _)) if w.eq_ignore_ascii_case(word));
    let mut end = at;
    while matches!(
        (tokens.get(end + 1), tokens.get(end + 2)),
        (Some(Token::Dot), Some(Token::Word(..)))
    ) {
        end += 2;
    }
    word(end + 1, "as") && word(end + 2, "range")
}

/// The multirange type PostgreSQL makes for the range type `name`: its first `range` replaced with `multirange`, else
/// `_multirange` after it.
fn multirange_of(name: &str) -> String {
    // As PostgreSQL's makeMultirangeTypeName: the first `range` becomes `multirange`; else `_multirange` follows the
    // name, clipped so the whole fits in an identifier.
    match name.find("range") {
        Some(at) => format!("{}multi{}", &name[..at], &name[at..]),
        None => {
            let mut end = MULTIRANGE_BASE_BYTES.min(name.len());
            while !name.is_char_boundary(end) {
                end -= 1;
            }
            format!("{}_multirange", &name[..end])
        }
    }
}

/// The last part of the qualified name at `tokens[at]` (`billing . cents` is `cents`), if one is there.
fn qualified_last<'a>(tokens: &[Token<'a>], mut at: usize) -> Option<&'a str> {
    let Some(Token::Word(mut last, _)) = tokens.get(at).copied() else {
        return None;
    };
    while let (Some(Token::Dot), Some(Token::Word(part, _))) = (tokens.get(at + 1), tokens.get(at + 2)) {
        last = part;
        at += 2;
    }
    Some(last)
}
