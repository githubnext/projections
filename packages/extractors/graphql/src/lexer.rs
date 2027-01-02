//! GraphQL's lexical grammar (the October 2021 specification, section 2.1): punctuators, names, numbers and strings,
//! each with the line it starts on. Whitespace, line terminators, commas and comments are ignored, as the grammar says.

use crate::failure::at_line;
use anyhow::Result;

/// One lexical token.
#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    /// One of `! $ & ( ) : = @ [ ] { | }`.
    Punctuator(char),
    /// `...`, which only operations and fragments use.
    Spread,
    Name(String),
    /// An integer as written.
    Int(String),
    /// A float as written.
    Float(String),
    /// A string's value, its escapes read and a block string's indentation removed.
    String(String),
}

/// A token and the line it starts on, counted from 1.
#[derive(Clone, Debug, PartialEq)]
pub struct Lexed {
    pub token: Token,
    pub line: usize,
}

const PUNCTUATORS: &str = "!$&():=@[]{|}";

/// The tokens of `source`, in order.
pub fn lex(source: &str) -> Result<Vec<Lexed>> {
    let mut lexer = Lexer {
        chars: source.chars().collect(),
        at: 0,
        line: 1,
    };
    let mut tokens = vec![];
    while let Some(lexed) = lexer.next()? {
        tokens.push(lexed);
    }
    Ok(tokens)
}

struct Lexer {
    chars: Vec<char>,
    at: usize,
    line: usize,
}

impl Lexer {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.at + ahead).copied()
    }

    /// Moves past one character, counting the lines it ends: `\r\n` is one line terminator.
    fn bump(&mut self) -> Option<char> {
        let c = self.peek(0)?;
        self.at += 1;
        if c == '\n' || (c == '\r' && self.peek(0) != Some('\n')) {
            self.line += 1;
        }
        Some(c)
    }

    fn skip_ignored(&mut self) {
        while let Some(c) = self.peek(0) {
            match c {
                '\u{feff}' | ' ' | '\t' | '\n' | '\r' | ',' => {
                    self.bump();
                }
                '#' => {
                    while self.peek(0).is_some_and(|c| c != '\n' && c != '\r') {
                        self.bump();
                    }
                }
                _ => return,
            }
        }
    }

    fn next(&mut self) -> Result<Option<Lexed>> {
        self.skip_ignored();
        let line = self.line;
        let Some(c) = self.peek(0) else { return Ok(None) };
        let token = if PUNCTUATORS.contains(c) {
            self.bump();
            Token::Punctuator(c)
        } else if c == '.' {
            if self.peek(1) != Some('.') || self.peek(2) != Some('.') {
                return Err(at_line(line, "unexpected `.`"));
            }
            self.at += 3;
            Token::Spread
        } else if c == '_' || c.is_ascii_alphabetic() {
            let start = self.at;
            while self.peek(0).is_some_and(|c| c == '_' || c.is_ascii_alphanumeric()) {
                self.bump();
            }
            Token::Name(self.chars[start..self.at].iter().collect())
        } else if c == '-' || c.is_ascii_digit() {
            self.number(line)?
        } else if c == '"' {
            if self.peek(1) == Some('"') && self.peek(2) == Some('"') {
                self.block_string(line)?
            } else {
                self.string(line)?
            }
        } else {
            return Err(at_line(line, format!("unexpected character {c:?}")));
        };
        Ok(Some(Lexed { token, line }))
    }

    fn digits(&mut self) -> usize {
        let start = self.at;
        while self.peek(0).is_some_and(|c| c.is_ascii_digit()) {
            self.bump();
        }
        self.at - start
    }

    fn number(&mut self, line: usize) -> Result<Token> {
        let start = self.at;
        if self.peek(0) == Some('-') {
            self.bump();
        }
        if self.digits() == 0 {
            return Err(at_line(line, "a number needs digits"));
        }
        let mut float = false;
        if self.peek(0) == Some('.') {
            self.bump();
            float = true;
            if self.digits() == 0 {
                return Err(at_line(line, "a number's fraction needs digits"));
            }
        }
        if matches!(self.peek(0), Some('e' | 'E')) {
            self.bump();
            float = true;
            if matches!(self.peek(0), Some('+' | '-')) {
                self.bump();
            }
            if self.digits() == 0 {
                return Err(at_line(line, "a number's exponent needs digits"));
            }
        }
        let text: String = self.chars[start..self.at].iter().collect();
        Ok(if float { Token::Float(text) } else { Token::Int(text) })
    }

    fn string(&mut self, line: usize) -> Result<Token> {
        self.bump();
        let mut value = String::new();
        loop {
            match self.bump() {
                None | Some('\n' | '\r') => return Err(at_line(line, "a string isn't closed")),
                Some('"') => return Ok(Token::String(value)),
                Some('\\') => value.push(self.escape(line)?),
                Some(c) => value.push(c),
            }
        }
    }

    fn escape(&mut self, line: usize) -> Result<char> {
        Ok(match self.bump() {
            Some('"') => '"',
            Some('\\') => '\\',
            Some('/') => '/',
            Some('b') => '\u{8}',
            Some('f') => '\u{c}',
            Some('n') => '\n',
            Some('r') => '\r',
            Some('t') => '\t',
            Some('u') => return self.unicode(line),
            other => return Err(at_line(line, format!("unknown escape \\{}", other.unwrap_or(' ')))),
        })
    }

    /// `\uXXXX`, a surrogate pair of them, or `\u{X…}`.
    fn unicode(&mut self, line: usize) -> Result<char> {
        let code = if self.peek(0) == Some('{') {
            self.bump();
            let mut hex = String::new();
            while let Some(c) = self.bump() {
                if c == '}' {
                    break;
                }
                hex.push(c);
            }
            u32::from_str_radix(&hex, 16).ok()
        } else {
            let high = self.hex4();
            match high {
                Some(high @ 0xD800..=0xDBFF) if self.peek(0) == Some('\\') && self.peek(1) == Some('u') => {
                    self.at += 2;
                    self.hex4()
                        .filter(|low| (0xDC00..=0xDFFF).contains(low))
                        .map(|low| 0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00))
                }
                other => other,
            }
        };
        code.and_then(char::from_u32).ok_or_else(|| at_line(line, "invalid unicode escape"))
    }

    fn hex4(&mut self) -> Option<u32> {
        let hex: String = (0..4).filter_map(|_| self.bump()).collect();
        (hex.len() == 4).then(|| u32::from_str_radix(&hex, 16).ok()).flatten()
    }

    fn block_string(&mut self, line: usize) -> Result<Token> {
        self.at += 3;
        let mut raw = String::new();
        loop {
            if self.peek(0) == Some('"') && self.peek(1) == Some('"') && self.peek(2) == Some('"') {
                self.at += 3;
                return Ok(Token::String(block_value(&raw)));
            }
            if self.peek(0) == Some('\\') && (1..=3).all(|ahead| self.peek(ahead) == Some('"')) {
                self.at += 4;
                raw.push_str("\"\"\"");
                continue;
            }
            match self.bump() {
                None => return Err(at_line(line, "a block string isn't closed")),
                Some(c) => raw.push(c),
            }
        }
    }
}

/// A block string's value: its common indentation removed, and its leading and trailing blank lines (the
/// specification's `BlockStringValue`).
fn block_value(raw: &str) -> String {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let indent = |line: &str| line.len() - line.trim_start_matches([' ', '\t']).len();
    let common = lines
        .iter()
        .skip(1)
        .filter(|line| !line.trim_start_matches([' ', '\t']).is_empty())
        .map(|line| indent(line))
        .min();
    let dedented: Vec<&str> = lines
        .iter()
        .enumerate()
        .map(|(index, line)| match common {
            Some(common) if index > 0 => &line[common.min(line.len())..],
            _ => line,
        })
        .collect();
    // The leading and trailing blank lines are cut in one step each, never one line at a time.
    let blank = |line: &&str| line.trim_matches([' ', '\t']).is_empty();
    let Some(first) = dedented.iter().position(|line| !blank(line)) else {
        return String::new();
    };
    let last = dedented.iter().rposition(|line| !blank(line)).unwrap_or(first);
    dedented[first..=last].join("\n")
}
