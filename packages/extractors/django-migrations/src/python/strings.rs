//! String literals: their prefixes, quotes and escapes.

use super::lex::{Kind, Token};
use anyhow::{Result, bail};

/// The string literal whose prefix starts at `start` and quote at `quote`: its
/// token, the index after it and the newlines it spans.
pub(super) fn string(
    chars: &[(usize, char)],
    start: usize,
    quote: usize,
    prefix: &str,
    source: &str,
    line: usize,
    path: &str,
) -> Result<(Token, usize, usize)> {
    let at = |i: usize| chars.get(i).map(|(_, c)| *c);
    let offset = |i: usize| chars.get(i).map_or(source.len(), |(o, _)| *o);
    let q = chars[quote].1;
    let triple = at(quote + 1) == Some(q) && at(quote + 2) == Some(q);
    let raw = prefix.contains(['r', 'R']);
    // f-strings and t-strings interpolate, and bytes aren't text: both are kept as written.
    let opaque = prefix.contains(['f', 'F', 't', 'T', 'b', 'B']);
    let mut i = quote + if triple { 3 } else { 1 };
    let mut text = String::new();
    let mut spanned = 0;
    loop {
        let Some(c) = at(i) else {
            bail!("{path}:{line}: unterminated string");
        };
        if c == q && (!triple || (at(i + 1) == Some(q) && at(i + 2) == Some(q))) {
            i += if triple { 3 } else { 1 };
            break;
        }
        if c == '\n' {
            if !triple {
                bail!("{path}:{line}: unterminated string");
            }
            spanned += 1;
        }
        if c == '\\' {
            let Some(next) = at(i + 1) else {
                bail!("{path}:{line}: unterminated string");
            };
            i += 2;
            if next == '\n' {
                spanned += 1;
            }
            if raw {
                text.push(c);
                text.push(next);
                continue;
            }
            match next {
                '\n' => {}
                'n' => text.push('\n'),
                't' => text.push('\t'),
                'r' => text.push('\r'),
                'a' => text.push('\x07'),
                'b' => text.push('\x08'),
                'f' => text.push('\x0c'),
                'v' => text.push('\x0b'),
                '\\' | '\'' | '"' => text.push(next),
                '0'..='7' => {
                    let mut digits = next.to_string();
                    while digits.len() < 3 && at(i).is_some_and(|c| c.is_digit(8)) {
                        digits.push(chars[i].1);
                        i += 1;
                    }
                    text.extend(u32::from_str_radix(&digits, 8).ok().and_then(char::from_u32));
                }
                'x' | 'u' | 'U' => {
                    let width = match next {
                        'x' => 2,
                        'u' => 4,
                        _ => 8,
                    };
                    let digits: String = (0..width).filter_map(|k| at(i + k)).collect();
                    match u32::from_str_radix(&digits, 16).ok().and_then(char::from_u32) {
                        Some(decoded) if digits.len() == width => {
                            text.push(decoded);
                            i += width;
                        }
                        _ => {
                            text.push('\\');
                            text.push(next);
                        }
                    }
                }
                other => {
                    text.push('\\');
                    text.push(other);
                }
            }
            continue;
        }
        text.push(c);
        i += 1;
    }
    let written = source[offset(start)..offset(i)].to_owned();
    let token = Token {
        kind: Kind::Str {
            text: if opaque { written.clone() } else { text },
            opaque,
        },
        text: written,
        line,
        start: offset(start),
        end: offset(i),
    };
    Ok((token, i, spanned))
}
