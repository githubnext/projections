//! A TypeScript tokenizer, enough to find decorators, classes and calls without the TypeScript compiler: it skips
//! comments, and reads strings, template literals (with their substitutions) and regular expression literals as one
//! token each, so a `@Get(` inside any of them is never read as a decorator.

mod literals;

use anyhow::{Result, bail};

/// What a token is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// An identifier or keyword, `#private` names included.
    Ident,
    /// A `'…'` or `"…"` string.
    Str,
    /// A `` `…` `` template literal.
    Template,
    Number,
    /// A `/…/flags` regular expression literal.
    Regex,
    /// Punctuation or an operator.
    Punct,
}

/// One token of a source file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: Kind,
    /// Its text, as written.
    pub text: String,
    /// A string's value, or a template literal's when it has no substitutions.
    pub value: Option<String>,
    /// The line it starts on, from 1.
    pub line: usize,
    /// Whether whitespace or a comment comes before it.
    pub spaced: bool,
}

impl Token {
    /// Whether it is the punctuation `text`.
    pub fn is(&self, text: &str) -> bool {
        self.kind == Kind::Punct && self.text == text
    }

    /// Whether it is the identifier or keyword `text`.
    pub fn is_word(&self, text: &str) -> bool {
        self.kind == Kind::Ident && self.text == text
    }
}

/// Operators read as one token, longest first.
const OPERATORS: [&str; 16] = [
    "...", "===", "!==", "=>", "?.", "++", "--", "&&", "||", "??", "==", "!=", "<=", ">=", "**", "::",
];

/// Keywords after which a `/` starts a regular expression rather than a division.
const BEFORE_EXPRESSION: [&str; 14] = [
    "return",
    "typeof",
    "instanceof",
    "in",
    "of",
    "new",
    "delete",
    "void",
    "throw",
    "case",
    "do",
    "else",
    "yield",
    "await",
];

/// The tokens of `source`; an error names the line of a string, template literal or comment that never ends.
pub fn tokenize(source: &str) -> Result<Vec<Token>> {
    let mut lexer = Lexer {
        chars: source.chars().collect(),
        at: 0,
        line: 1,
        tokens: Vec::new(),
        spaced: false,
    };
    lexer.skip_shebang();
    lexer.run()?;
    Ok(lexer.tokens)
}

pub(crate) struct Lexer {
    chars: Vec<char>,
    at: usize,
    line: usize,
    tokens: Vec<Token>,
    spaced: bool,
}

fn ident_start(c: char) -> bool {
    c == '_' || c == '$' || c.is_alphabetic()
}

fn ident_part(c: char) -> bool {
    ident_start(c) || c.is_alphanumeric() || c == '\u{200c}' || c == '\u{200d}'
}

impl Lexer {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.at + ahead).copied()
    }

    fn skip_shebang(&mut self) {
        if self.peek(0) == Some('#') && self.peek(1) == Some('!') {
            while self.peek(0).is_some_and(|c| c != '\n') {
                self.at += 1;
            }
        }
    }

    fn run(&mut self) -> Result<()> {
        while let Some(c) = self.peek(0) {
            if self.skip_space(c)? {
                continue;
            }
            let (start, line) = (self.at, self.line);
            let (kind, value) = self.token(c)?;
            self.tokens.push(Token {
                kind,
                text: self.chars[start..self.at].iter().collect(),
                value,
                line,
                spaced: std::mem::take(&mut self.spaced),
            });
        }
        Ok(())
    }

    /// Skips the whitespace or comment at `c`, if it is one.
    fn skip_space(&mut self, c: char) -> Result<bool> {
        let skipped = match (c, self.peek(1)) {
            ('\n', _) => {
                self.line += 1;
                self.at += 1;
                true
            }
            (c, _) if c.is_whitespace() || c == '\u{feff}' => {
                self.at += 1;
                true
            }
            ('/', Some('/')) => {
                self.skip_line_comment();
                true
            }
            ('/', Some('*')) => {
                self.skip_block_comment()?;
                true
            }
            _ => false,
        };
        self.spaced |= skipped;
        Ok(skipped)
    }

    fn skip_line_comment(&mut self) {
        while self.peek(0).is_some_and(|c| c != '\n') {
            self.at += 1;
        }
    }

    fn skip_block_comment(&mut self) -> Result<()> {
        let line = self.line;
        self.at += 2;
        loop {
            match (self.peek(0), self.peek(1)) {
                (None, _) => bail!("line {line}: a comment never ends"),
                (Some('*'), Some('/')) => {
                    self.at += 2;
                    return Ok(());
                }
                (Some('\n'), _) => self.line += 1,
                _ => {}
            }
            self.at += 1;
        }
    }

    /// Reads the token that starts with `c`: its kind, and its value when it is a string.
    fn token(&mut self, c: char) -> Result<(Kind, Option<String>)> {
        let next = self.peek(1);
        Ok(match c {
            '\'' | '"' => (Kind::Str, Some(self.string(c)?)),
            '`' => self.template()?,
            '/' if self.regex_allowed() && self.regex() => (Kind::Regex, None),
            c if c.is_ascii_digit() || (c == '.' && next.is_some_and(|n| n.is_ascii_digit())) => {
                self.number();
                (Kind::Number, None)
            }
            c if ident_start(c) || (c == '#' && next.is_some_and(ident_start)) => {
                self.at += 1;
                while self.peek(0).is_some_and(ident_part) {
                    self.at += 1;
                }
                (Kind::Ident, None)
            }
            _ => {
                self.punct();
                (Kind::Punct, None)
            }
        })
    }

    /// Whether a `/` here starts a regular expression: at the start, after an operator or opening bracket, or after
    /// a keyword that an expression follows; not after a value, a closing bracket or `++` and `--`.
    fn regex_allowed(&self) -> bool {
        let Some(last) = self.tokens.last() else {
            return true;
        };
        match last.kind {
            Kind::Punct => !matches!(last.text.as_str(), ")" | "]" | "}" | "++" | "--"),
            Kind::Ident => BEFORE_EXPRESSION.contains(&last.text.as_str()),
            _ => false,
        }
    }

    fn number(&mut self) {
        while let Some(c) = self.peek(0) {
            let exponent_sign = (c == '+' || c == '-') && matches!(self.chars.get(self.at.wrapping_sub(1)), Some('e' | 'E'));
            if !(c.is_ascii_alphanumeric() || c == '_' || c == '.' || exponent_sign) {
                break;
            }
            self.at += 1;
        }
    }

    fn punct(&mut self) {
        let rest: String = self.chars[self.at..(self.at + 3).min(self.chars.len())].iter().collect();
        let length = OPERATORS
            .iter()
            .find(|operator| rest.starts_with(*operator))
            .map_or(1, |operator| operator.len());
        self.at += length;
    }
}

#[cfg(test)]
mod tests;
