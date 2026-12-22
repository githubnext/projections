//! Splits Java or Kotlin source into tokens with their lines. Comments are
//! dropped; string, text block, raw string and character literals are kept
//! whole, so nothing inside them is read as code.

mod literals;

use anyhow::{Result, bail};

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(String),
    Str(String),
    /// A Kotlin string with templates (`"${PREFIX}orders"`, `"$name"`), in pieces.
    Template(Vec<Piece>),
    Char,
    Num(String),
    Punct(char),
}

/// A piece of a Kotlin string template: text, or the code of a `${…}` or `$name` template.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Text(String),
    Code(String),
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub line: usize,
    /// Whether a line break separates it from the previous token: Kotlin ends a
    /// statement there.
    pub newline: bool,
}

/// Lexer state: the source characters, the position and line, and the tokens so far.
struct Lexer<'a> {
    chars: Vec<char>,
    i: usize,
    line: usize,
    newline: bool,
    /// Whether a line break preceded the token being read.
    starts_line: bool,
    kotlin: bool,
    path: &'a str,
    tokens: Vec<Token>,
}

fn identifier_start(c: char) -> bool {
    c.is_alphabetic() || c == '_' || c == '$'
}

fn identifier_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

impl Lexer<'_> {
    fn peek(&self, offset: usize) -> Option<char> {
        self.chars.get(self.i + offset).copied()
    }

    fn push(&mut self, tok: Tok, line: usize) {
        self.tokens.push(Token {
            tok,
            line,
            newline: self.starts_line,
        });
        // Line breaks inside a literal don't separate it from the next token.
        self.newline = false;
    }

    fn error(&self, line: usize, message: &str) -> anyhow::Error {
        crate::failure::Unreadable {
            step: "read",
            path: self.path.to_owned(),
            line,
            message: message.to_owned(),
        }
        .into()
    }

    /// Advances over `count` characters, counting the line breaks among them.
    fn advance(&mut self, count: usize) {
        for _ in 0..count {
            if self.peek(0) == Some('\n') {
                self.line += 1;
                self.newline = true;
            }
            self.i += 1;
        }
    }

    fn identifier(&mut self) {
        let start = self.i;
        while self.peek(0).is_some_and(identifier_char) {
            self.i += 1;
        }
        let text: String = self.chars[start..self.i].iter().collect();
        self.push(Tok::Ident(text), self.line);
    }

    /// A Kotlin identifier in backticks, such as `` `when` ``.
    fn quoted_identifier(&mut self) -> Result<()> {
        let line = self.line;
        let start = self.i + 1;
        let Some(length) = self.chars[start..].iter().position(|c| *c == '`' || *c == '\n') else {
            bail!(self.error(line, "unclosed backtick identifier"));
        };
        if self.chars[start + length] != '`' {
            bail!(self.error(line, "unclosed backtick identifier"));
        }
        let text: String = self.chars[start..start + length].iter().collect();
        self.i = start + length + 1;
        self.push(Tok::Ident(text), line);
        Ok(())
    }

    /// `@` right after an identifier is a Kotlin label (`this@Outer`, `return@forEach`), not an annotation.
    fn at(&mut self) {
        let label = self.kotlin && self.i > 0 && identifier_char(self.chars[self.i - 1]);
        self.i += 1;
        if label {
            while self.peek(0).is_some_and(identifier_char) {
                self.i += 1;
            }
        } else {
            self.push(Tok::Punct('@'), self.line);
        }
    }

    fn token(&mut self, c: char) -> Result<()> {
        let comment = c == '/' && matches!(self.peek(1), Some('/' | '*'));
        if !comment && !c.is_whitespace() {
            self.starts_line = std::mem::take(&mut self.newline);
        }
        match c {
            '/' if self.peek(1) == Some('/') => self.line_comment(),
            '/' if self.peek(1) == Some('*') => self.block_comment()?,
            '"' => self.string()?,
            '\'' => self.character()?,
            '`' if self.kotlin => self.quoted_identifier()?,
            '@' => self.at(),
            c if c.is_ascii_digit() || (c == '.' && self.peek(1).is_some_and(|d| d.is_ascii_digit())) => self.number(),
            c if identifier_start(c) => self.identifier(),
            c if c.is_whitespace() => self.advance(1),
            c => {
                self.push(Tok::Punct(c), self.line);
                self.i += 1;
            }
        }
        Ok(())
    }
}

/// The tokens of a Java (`kotlin` false) or Kotlin source file.
pub fn lex(source: &str, path: &str, kotlin: bool) -> Result<Vec<Token>> {
    let mut lexer = Lexer {
        chars: source.trim_start_matches('\u{feff}').chars().collect(),
        i: 0,
        line: 1,
        newline: true,
        starts_line: true,
        kotlin,
        path,
        tokens: Vec::new(),
    };
    while let Some(c) = lexer.peek(0) {
        lexer.token(c)?;
    }
    Ok(lexer.tokens)
}

#[cfg(test)]
mod tests;
