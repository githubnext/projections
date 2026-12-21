//! Elixir source as tokens: names, aliases, atoms, keyword keys, strings,
//! charlists, sigils (heredocs included), numbers, character literals,
//! operators and brackets. Comments are dropped; newlines are kept, since
//! they end statements.

use anyhow::Result;

#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    /// A lowercase name: a variable, a function, or a reserved word (`do`, `end`, `fn`, `when`, `true`).
    Ident(String),
    /// A capitalized name, one segment of an alias.
    Alias(String),
    Atom(String),
    /// A keyword key (`only:` or `"name":`), its colon consumed.
    Key(String),
    Str {
        value: String,
        interpolated: bool,
    },
    Charlist(String),
    Sigil {
        letter: String,
        content: String,
        modifiers: String,
    },
    Number(String),
    /// `?a`, as written.
    Char(String),
    /// `&1`, as written.
    Capture(String),
    Op(String),
    /// `( ) [ ] { } , ;`, `%{` as `%{`, `%` before a struct's name, and `<<`/`>>`.
    Punct(&'static str),
    Newline,
    Eof,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub tok: Tok,
    pub start: usize,
    pub end: usize,
    pub line: usize,
    /// Whether whitespace precedes it on its line.
    pub spaced: bool,
}

/// Operators, longest first so the longest match wins.
const OPERATORS: &[&str] = &[
    "~~~", "===", "!==", "<<<", "//", ">>>", "<<~", "~>>", "<~>", "|||", "&&&", "^^^", "+++", "---", "...", "\\\\", "|>", "==", "!=", "=~",
    "<=", ">=", "&&", "||", "++", "--", "..", "<>", "->", "<-", "=>", "::", "<~", "~>", "**", "<", ">", "+", "-", "*", "/", "=", "|", "!",
    "^", "&", "@", ".", "~", "?", ":",
];

fn name_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The closing delimiter of a sigil opened with `open`.
fn closing(open: char) -> Option<char> {
    Some(match open {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '<' => '>',
        '"' | '\'' | '|' | '/' => open,
        _ => return None,
    })
}

struct Lexer<'a> {
    text: &'a str,
    at: usize,
    line: usize,
    path: &'a str,
}

impl<'a> Lexer<'a> {
    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn peek_at(&self, n: usize) -> Option<char> {
        self.rest().chars().nth(n)
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at += c.len_utf8();
        if c == '\n' {
            self.line += 1;
        }
        Some(c)
    }

    fn error(&self, line: usize, message: &str) -> anyhow::Error {
        crate::SyntaxError::at(self.path, line, message)
    }

    fn number(&mut self) -> Tok {
        let start = self.at;
        let rest = self.rest();
        if rest.starts_with("0x") || rest.starts_with("0b") || rest.starts_with("0o") {
            self.at += 2;
            while self.peek().is_some_and(|c| c.is_ascii_hexdigit() || c == '_') {
                self.at += 1;
            }
        } else {
            while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '_') {
                self.at += 1;
            }
            if self.peek() == Some('.') && self.peek_at(1).is_some_and(|c| c.is_ascii_digit()) {
                self.at += 1;
                while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '_') {
                    self.at += 1;
                }
                if matches!(self.peek(), Some('e' | 'E')) {
                    let sign = usize::from(matches!(self.peek_at(1), Some('+' | '-')));
                    if self.peek_at(1 + sign).is_some_and(|c| c.is_ascii_digit()) {
                        self.at += 1 + sign;
                        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                            self.at += 1;
                        }
                    }
                }
            }
        }
        Tok::Number(self.text[start..self.at].replace('_', ""))
    }

    /// A name's characters, with a trailing `?` or `!`.
    fn name(&mut self) -> String {
        let start = self.at;
        while self.peek().is_some_and(name_char) {
            self.bump();
        }
        if matches!(self.peek(), Some('?' | '!')) && self.peek_at(1) != Some('=') {
            self.bump();
        }
        self.text[start..self.at].to_owned()
    }

    /// Whether a `:` at the cursor ends a keyword key: one followed by whitespace, not `::`.
    fn key_colon(&self) -> bool {
        self.peek() == Some(':') && self.peek_at(1).is_none_or(|c| c.is_whitespace())
    }

    fn token(&mut self, line: usize) -> Result<Tok> {
        let c = self.peek().expect("a character");
        let rest = self.rest();
        if c == '\n' {
            self.bump();
            return Ok(Tok::Newline);
        }
        if c == '"' || c == '\'' {
            self.bump();
            let (value, interpolated) = self.quoted(c, true, line)?;
            if c == '"' && self.key_colon() {
                self.bump();
                return Ok(Tok::Key(value));
            }
            return Ok(if c == '"' {
                Tok::Str { value, interpolated }
            } else {
                Tok::Charlist(value)
            });
        }
        if c == '~' && self.peek_at(1).is_some_and(|c| c.is_ascii_alphabetic()) {
            return self.sigil(line);
        }
        if c.is_ascii_digit() {
            return Ok(self.number());
        }
        if name_start(c) {
            let name = self.name();
            if self.key_colon() {
                self.bump();
                return Ok(Tok::Key(name));
            }
            if name == "not" && self.rest().starts_with(" in ") {
                self.at += 3;
                return Ok(Tok::Op("not in".into()));
            }
            return Ok(if c.is_uppercase() { Tok::Alias(name) } else { Tok::Ident(name) });
        }
        if c == ':' && !rest.starts_with("::") {
            let next = self.peek_at(1);
            if next == Some('"') || next == Some('\'') {
                self.at += 2;
                let (value, _) = self.quoted(next.unwrap(), true, line)?;
                return Ok(Tok::Atom(value));
            }
            if next.is_some_and(name_start) {
                self.bump();
                let mut name = self.name();
                // `:nonode@nohost`
                while self.peek() == Some('@') && self.peek_at(1).is_some_and(name_char) {
                    self.bump();
                    name.push('@');
                    name.push_str(&self.name());
                }
                return Ok(Tok::Atom(name));
            }
            // An operator's atom: `:+`, `:<<>>`, `:"."`.
            for op in ["..//", "<<>>", "%{}", "{}", "%", "[]"].iter().chain(OPERATORS.iter()) {
                if rest[1..].starts_with(op) {
                    self.at += 1 + op.len();
                    return Ok(Tok::Atom((*op).to_owned()));
                }
            }
        }
        if c == '?' {
            let next = self.peek_at(1);
            if let Some(next) = next.filter(|c| !c.is_whitespace()) {
                let start = self.at;
                self.at += 1 + next.len_utf8();
                if next == '\\'
                    && let Some(escaped) = self.peek()
                {
                    self.at += escaped.len_utf8();
                }
                return Ok(Tok::Char(self.text[start..self.at].to_owned()));
            }
        }
        if c == '&' && self.peek_at(1).is_some_and(|c| c.is_ascii_digit()) {
            let start = self.at;
            self.bump();
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.bump();
            }
            return Ok(Tok::Capture(self.text[start..self.at].to_owned()));
        }
        // `<<<`, `<<~` and `>>>` are operators.
        if rest.starts_with("%{")
            || (rest.starts_with("<<") && !rest[2..].starts_with(['<', '~']))
            || (rest.starts_with(">>") && !rest[2..].starts_with('>'))
        {
            self.at += 2;
            return Ok(Tok::Punct(match &rest[..2] {
                "%{" => "%{",
                "<<" => "<<",
                _ => ">>",
            }));
        }
        if c == '%' {
            self.bump();
            return Ok(Tok::Punct("%"));
        }
        for punct in ["(", ")", "[", "]", "{", "}", ",", ";"] {
            if rest.starts_with(punct) {
                self.bump();
                return Ok(Tok::Punct(punct));
            }
        }
        for op in OPERATORS {
            if rest.starts_with(op) {
                self.at += op.len();
                // An operator's keyword key, as in `import Kernel, except: [==: 2]`.
                if !op.contains(':') && self.key_colon() {
                    self.bump();
                    return Ok(Tok::Key((*op).to_owned()));
                }
                return Ok(Tok::Op((*op).to_owned()));
            }
        }
        Err(crate::SyntaxError::at(self.path, line, format!("unexpected character {c:?}")))
    }
}

/// The tokens of `text`, ending with [`Tok::Eof`].
pub fn tokens(text: &str, path: &str) -> Result<Vec<Token>> {
    let mut lexer = Lexer {
        text,
        at: 0,
        line: 1,
        path,
    };
    let mut tokens = vec![];
    loop {
        let before = lexer.at;
        while lexer.peek().is_some_and(|c| c != '\n' && c.is_whitespace()) {
            lexer.bump();
        }
        // A backslash at the end of a line continues it.
        if lexer.rest().starts_with("\\\n") {
            lexer.bump();
            lexer.bump();
            continue;
        }
        if lexer.peek() == Some('#') {
            while lexer.peek().is_some_and(|c| c != '\n') {
                lexer.bump();
            }
        }
        let spaced = lexer.at > before;
        let (start, line) = (lexer.at, lexer.line);
        if lexer.peek().is_none() {
            tokens.push(Token {
                tok: Tok::Eof,
                start,
                end: start,
                line,
                spaced,
            });
            return Ok(tokens);
        }
        let tok = lexer.token(line)?;
        tokens.push(Token {
            tok,
            start,
            end: lexer.at,
            line,
            spaced,
        });
    }
}

mod strings;
#[cfg(test)]
mod tests;
