//! Python tokens, as far as reading the literal arguments of a call in `setup.py` needs: never run.

/// A Python token, as far as reading literal call arguments needs: names, strings, operators, and anything else.
#[derive(Debug, PartialEq)]
pub(super) enum Token {
    Name(String),
    /// A string's value; `None` for one that isn't a plain string literal (an f-string, bytes).
    String(Option<String>),
    Op(String),
    Other,
}

impl Token {
    pub(super) fn op(op: &str) -> Token {
        Token::Op(op.to_owned())
    }
}

/// A token and the line (from 1) it starts on.
#[derive(Debug)]
pub(super) struct Spanned {
    pub(super) token: Token,
    pub(super) line: usize,
}

/// The operators of two characters that matter to telling `=` and `**` from others.
const PAIRS: [&str; 18] = [
    "**", "//", "->", ":=", "==", "!=", "<=", ">=", "<<", ">>", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=",
];

/// `text` as Python tokens, comments and line structure left out.
pub(super) fn tokenize(text: &str) -> Vec<Spanned> {
    let characters: Vec<char> = text.chars().collect();
    let mut tokens = vec![];
    let (mut at, mut line) = (0, 1);
    while let Some(&character) = characters.get(at) {
        let start = line;
        match character {
            '\n' => {
                line += 1;
                at += 1;
            }
            '#' => {
                while characters.get(at).is_some_and(|c| *c != '\n') {
                    at += 1;
                }
            }
            c if c.is_whitespace() || c == '\\' => at += 1,
            '\'' | '"' => tokens.push(Spanned {
                token: Token::String(string(&characters, &mut at, &mut line, "")),
                line: start,
            }),
            c if c.is_alphabetic() || c == '_' => {
                let begin = at;
                while characters.get(at).is_some_and(|c| c.is_alphanumeric() || *c == '_') {
                    at += 1;
                }
                let word: String = characters[begin..at].iter().collect();
                let prefix = word.to_lowercase();
                let token = if characters.get(at).is_some_and(|c| matches!(c, '\'' | '"'))
                    && prefix.len() <= 2
                    && prefix.chars().all(|c| matches!(c, 'r' | 'u' | 'b' | 'f' | 't'))
                {
                    Token::String(string(&characters, &mut at, &mut line, &prefix))
                } else {
                    Token::Name(word)
                };
                tokens.push(Spanned { token, line: start });
            }
            c if c.is_ascii_digit() => {
                while characters.get(at).is_some_and(|c| c.is_alphanumeric() || matches!(c, '.' | '_')) {
                    at += 1;
                }
                tokens.push(Spanned {
                    token: Token::Other,
                    line: start,
                });
            }
            c => {
                let pair: String = characters[at..(at + 2).min(characters.len())].iter().collect();
                let op = if PAIRS.contains(&pair.as_str()) { pair } else { c.to_string() };
                at += op.chars().count();
                tokens.push(Spanned {
                    token: Token::Op(op),
                    line: start,
                });
            }
        }
    }
    tokens
}

/// The string literal starting at `at` (its quote), after `prefix`: its value, or `None` when it isn't a plain string
/// (`f`, `t` or `b`). Escapes are decoded unless it is raw.
fn string(characters: &[char], at: &mut usize, line: &mut usize, prefix: &str) -> Option<String> {
    let quote = characters[*at];
    let triple = characters.get(*at + 1) == Some(&quote) && characters.get(*at + 2) == Some(&quote);
    *at += if triple { 3 } else { 1 };
    let raw = prefix.contains('r');
    let mut value = String::new();
    while let Some(&character) = characters.get(*at) {
        if character == quote && (!triple || (characters.get(*at + 1) == Some(&quote) && characters.get(*at + 2) == Some(&quote))) {
            *at += if triple { 3 } else { 1 };
            break;
        }
        if character == '\n' {
            *line += 1;
            if !triple {
                break;
            }
        }
        *at += 1;
        if character != '\\' {
            value.push(character);
            continue;
        }
        let Some(&next) = characters.get(*at) else {
            break;
        };
        *at += 1;
        // A backslash before CRLF continues the line, as one before LF does.
        let escaped = if next == '\r' && characters.get(*at) == Some(&'\n') {
            *at += 1;
            '\n'
        } else {
            next
        };
        if escaped == '\n' {
            *line += 1;
        }
        match escaped {
            _ if raw => {
                value.push('\\');
                value.push(escaped);
            }
            '\n' => {}
            'n' => value.push('\n'),
            't' => value.push('\t'),
            'r' => value.push('\r'),
            '\\' | '\'' | '"' => value.push(escaped),
            other => {
                value.push('\\');
                value.push(other);
            }
        }
    }
    (!prefix.contains(['b', 'f', 't'])).then_some(value)
}
