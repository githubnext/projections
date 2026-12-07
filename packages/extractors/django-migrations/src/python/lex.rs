//! Python's tokens, grouped into logical lines with their indentation.

use super::strings::string;
use anyhow::{Result, bail};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Kind {
    Name,
    Number,
    Str { text: String, opaque: bool },
    Op,
}

#[derive(Clone, Debug)]
pub(super) struct Token {
    pub(super) kind: Kind,
    pub(super) text: String,
    pub(super) line: usize,
    pub(super) start: usize,
    pub(super) end: usize,
}

/// A logical line: its indentation and tokens.
pub(super) struct Line {
    pub(super) indent: usize,
    pub(super) tokens: Vec<Token>,
}

const OPERATORS: [&str; 26] = [
    "**=", "//=", ">>=", "<<=", "...", "->", ":=", "**", "//", "==", "!=", "<=", ">=", "<<", ">>", "+=", "-=", "*=", "/=", "%=", "&=",
    "|=", "^=", "@=", "<>", "~",
];

pub(super) fn tokenize(source: &str, path: &str) -> Result<Vec<Line>> {
    let chars: Vec<(usize, char)> = source.char_indices().collect();
    let at = |i: usize| chars.get(i).map(|(_, c)| *c);
    let offset = |i: usize| chars.get(i).map_or(source.len(), |(o, _)| *o);
    let mut lines = Vec::new();
    let mut tokens: Vec<Token> = Vec::new();
    let (mut i, mut line, mut depth) = (0, 1, 0usize);
    let mut indent = 0;
    let mut line_start = true;
    while i < chars.len() {
        let c = chars[i].1;
        if line_start {
            // The indentation of a new logical line.
            let mut width = 0;
            while let Some(c) = at(i) {
                match c {
                    ' ' => width += 1,
                    '\t' => width = (width / 8 + 1) * 8,
                    '\x0c' => width = 0,
                    _ => break,
                }
                i += 1;
            }
            indent = width;
            line_start = false;
            continue;
        }
        match c {
            '\n' => {
                line += 1;
                i += 1;
                if depth == 0 {
                    if !tokens.is_empty() {
                        lines.push(Line {
                            indent,
                            tokens: std::mem::take(&mut tokens),
                        });
                    }
                    line_start = true;
                }
            }
            '\r' | ' ' | '\t' | '\x0c' | '\u{feff}' => i += 1,
            '#' => {
                while at(i).is_some_and(|c| c != '\n') {
                    i += 1;
                }
            }
            '\\' if at(i + 1) == Some('\n') || (at(i + 1) == Some('\r') && at(i + 2) == Some('\n')) => {
                i += if at(i + 1) == Some('\r') { 3 } else { 2 };
                line += 1;
            }
            _ if c.is_alphabetic() || c == '_' => {
                let start = i;
                while at(i).is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    i += 1;
                }
                let word: String = chars[start..i].iter().map(|(_, c)| c).collect();
                if matches!(at(i), Some('\'' | '"')) && word.len() <= 2 && word.chars().all(|c| "rRbBuUfFtT".contains(c)) {
                    let (token, next, spanned) = string(&chars, start, i, &word, source, line, path)?;
                    tokens.push(token);
                    line += spanned;
                    i = next;
                } else {
                    tokens.push(Token {
                        kind: Kind::Name,
                        text: word,
                        line,
                        start: offset(start),
                        end: offset(i),
                    });
                }
            }
            '\'' | '"' => {
                let (token, next, spanned) = string(&chars, i, i, "", source, line, path)?;
                tokens.push(token);
                line += spanned;
                i = next;
            }
            _ if c.is_ascii_digit() || (c == '.' && at(i + 1).is_some_and(|c| c.is_ascii_digit())) => {
                let start = i;
                while let Some(c) = at(i) {
                    let hex = chars[start..i].iter().any(|(_, c)| matches!(c, 'x' | 'X'));
                    let exponent_sign = matches!(c, '+' | '-') && matches!(at(i - 1), Some('e' | 'E')) && !hex;
                    if c.is_ascii_alphanumeric() || c == '_' || c == '.' || exponent_sign {
                        i += 1;
                    } else {
                        break;
                    }
                }
                let text: String = chars[start..i].iter().map(|(_, c)| c).collect();
                tokens.push(Token {
                    kind: Kind::Number,
                    text,
                    line,
                    start: offset(start),
                    end: offset(i),
                });
            }
            _ => {
                let rest = &source[offset(i)..];
                let text = OPERATORS
                    .iter()
                    .find(|op| rest.starts_with(**op))
                    .map_or_else(|| c.to_string(), |op| (*op).to_owned());
                match text.as_str() {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" => {
                        if depth == 0 {
                            bail!("{path}:{line}: unbalanced {text}");
                        }
                        depth -= 1;
                    }
                    _ => {}
                }
                let width = text.chars().count();
                tokens.push(Token {
                    kind: Kind::Op,
                    text,
                    line,
                    start: offset(i),
                    end: offset(i + width),
                });
                i += width;
            }
        }
    }
    if depth != 0 {
        bail!("{path}:{line}: unclosed bracket at the end of the file");
    }
    if !tokens.is_empty() {
        lines.push(Line { indent, tokens });
    }
    Ok(lines)
}
