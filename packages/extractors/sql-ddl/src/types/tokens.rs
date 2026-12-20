//! SQL text as the tokens [`super::declarations`] reads: names, dots and anything else, past whitespace, comments,
//! string literals and dollar-quoted bodies.

use crate::constants::MAX_NESTING;

/// A token of SQL text as [`super::declarations`] reads it: a name (a quoted one without its quotes) and whether it is in a
/// string literal, a `.`, or anything else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Token<'a> {
    Word(&'a str, bool),
    Dot,
    Other,
}

/// Adds `text`'s [`Token`]s to `found`, without its whitespace and its `--` and (nested) `/* */` comments. A string
/// literal's text is read as SQL of its own, its tokens marked `literal`, so a comment marker in it ends with it. A
/// dollar-quoted body (`$$ ... $$`, `$fn$ ... $fn$`) is read on its own too, as the statements it usually holds.
pub(super) fn tokenize<'a>(text: &'a str, literal: bool, depth: usize, found: &mut Vec<Token<'a>>) {
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        if byte.is_ascii_whitespace() {
            at += 1;
        } else if text[at..].starts_with("--") {
            at = text[at..].find('\n').map_or(bytes.len(), |end| at + end);
        } else if text[at..].starts_with("/*") {
            at = comment_end(bytes, at);
        } else if let Some(tag) = dollar_tag(text, at) {
            // A dollar-quoted body is read on its own, so an apostrophe in it (`don't`) opens no literal past it.
            let body = at + tag.len();
            let close = text[body..].find(tag).map_or(bytes.len(), |end| body + end);
            nested(&text[body..close], literal, depth, found);
            at = (close + tag.len()).min(bytes.len());
        } else if byte == b'\'' {
            // `E'...'` takes backslash escapes; every literal takes a doubled quote.
            let escapes = at > 0 && bytes[at - 1].eq_ignore_ascii_case(&b'e') && (at < 2 || !word_byte(bytes[at - 2]));
            let close = literal_end(bytes, at + 1, escapes);
            nested(&text[at + 1..close], true, depth, found);
            at = (close + 1).min(bytes.len());
        } else if byte == b'"' || byte == b'`' {
            let close = text[at + 1..].find(char::from(byte)).map_or(bytes.len(), |end| at + 1 + end);
            found.push(Token::Word(&text[at + 1..close], literal));
            at = (close + 1).min(bytes.len());
        } else if word_byte(byte) {
            let start = at;
            while at < bytes.len() && word_byte(bytes[at]) {
                at += 1;
            }
            found.push(Token::Word(&text[start..at], literal));
        } else {
            found.push(if byte == b'.' { Token::Dot } else { Token::Other });
            at += 1;
        }
    }
}

/// A literal's or a dollar-quoted body's text, read as [`tokenize`] reads `text`, while it is nested no deeper than
/// [`MAX_NESTING`]; deeper, it is passed over, so no text costs more than that many readings.
fn nested<'a>(text: &'a str, literal: bool, depth: usize, found: &mut Vec<Token<'a>>) {
    if depth < MAX_NESTING {
        tokenize(text, literal, depth + 1, found);
    }
}

/// The dollar quote that opens at `at` (`$$`, `$body$`), if one does: not inside a name (`a$b`), and its tag a name.
fn dollar_tag(text: &str, at: usize) -> Option<&str> {
    let bytes = text.as_bytes();
    if bytes[at] != b'$' || (at > 0 && word_byte(bytes[at - 1])) {
        return None;
    }
    // The tag is a name, so the search ends at the first byte that can't be in one: each `$` costs only its tag.
    let length = bytes[at + 1..]
        .iter()
        .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_')
        .count();
    let close = at + 1 + length;
    let named = bytes.get(close) == Some(&b'$') && !bytes[at + 1..close].first().is_some_and(u8::is_ascii_digit);
    named.then(|| &text[at..=close])
}

/// Where the block comment opening at `start` ends, past its `*/`: comments nest, as PostgreSQL's do.
fn comment_end(bytes: &[u8], start: usize) -> usize {
    let (mut depth, mut at) = (0_usize, start);
    while at < bytes.len() {
        if bytes[at..].starts_with(b"/*") {
            depth += 1;
            at += 2;
        } else if bytes[at..].starts_with(b"*/") {
            depth -= 1;
            at += 2;
            if depth == 0 {
                return at;
            }
        } else {
            at += 1;
        }
    }
    bytes.len()
}

/// Where the string literal whose text starts at `start` closes: its next quote that isn't doubled (or, with
/// `escapes`, after a backslash).
fn literal_end(bytes: &[u8], start: usize, escapes: bool) -> usize {
    let mut at = start;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' if escapes => at += 2,
            b'\'' if bytes.get(at + 1) == Some(&b'\'') => at += 2,
            b'\'' => return at,
            _ => at += 1,
        }
    }
    bytes.len()
}

fn word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$') || !byte.is_ascii()
}
