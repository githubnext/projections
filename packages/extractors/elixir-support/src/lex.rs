//! Elixir source as tokens: names, aliases, atoms, keyword keys, strings,
//! charlists, sigils (heredocs included), numbers, character literals,
//! operators and brackets. Comments are dropped; newlines are kept, since
//! they end statements.

use anyhow::{Result, bail};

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
    "===", "!==", "<<<", "//", ">>>", "<<~", "~>>", "<~>", "|||", "&&&", "^^^", "+++", "---", "...", "\\\\", "|>", "==", "!=",
    "=~", "<=", ">=", "&&", "||", "++", "--", "..", "<>", "->", "<-", "=>", "::", "<~", "~>", "**", "<", ">", "+", "-",
    "*", "/", "=", "|", "!", "^", "&", "@", ".", "~", "?", ":",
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
        anyhow::anyhow!("{}:{line}: {message}", self.path)
    }

    /// Skips an interpolation's `#{...}`, the cursor after its `#{`, with the strings and braces inside it.
    fn interpolation(&mut self, line: usize) -> Result<()> {
        let mut depth = 1;
        while let Some(c) = self.peek() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        self.bump();
                        return Ok(());
                    }
                }
                '"' | '\'' => {
                    self.bump();
                    self.quoted(c, true, line)?;
                    continue;
                }
                _ => {}
            }
            self.bump();
        }
        Err(self.error(line, "unterminated interpolation"))
    }

    /// The content up to the first unescaped `close`, after its opening delimiter (delimiters don't nest, as in
    /// Elixir): decoded when `escapes`, and whether it interpolates.
    fn delimited(&mut self, close: char, escapes: bool, line: usize) -> Result<(String, bool)> {
        let mut value = String::new();
        let mut interpolated = false;
        loop {
            let Some(c) = self.bump() else {
                return Err(self.error(line, "unterminated string"));
            };
            if c == '\\' {
                let Some(escaped) = self.bump() else {
                    return Err(self.error(line, "unterminated string"));
                };
                if !escapes {
                    value.push('\\');
                    value.push(escaped);
                    continue;
                }
                match escaped {
                    'n' => value.push('\n'),
                    't' => value.push('\t'),
                    'r' => value.push('\r'),
                    '0' => value.push('\0'),
                    '\n' => {}
                    other => value.push(other),
                }
                continue;
            }
            if escapes && c == '#' && self.peek() == Some('{') {
                self.bump();
                let start = self.at;
                self.interpolation(line)?;
                interpolated = true;
                value.push_str("#{");
                value.push_str(&self.text[start..self.at]);
                continue;
            }
            if c == close {
                return Ok((value, interpolated));
            }
            value.push(c);
        }
    }

    /// A string or charlist after its opening quote, or a heredoc when it opens with three.
    fn quoted(&mut self, quote: char, escapes: bool, line: usize) -> Result<(String, bool)> {
        let triple: String = [quote, quote].iter().collect();
        if self.rest().starts_with(&triple) {
            self.at += 2;
            return self.heredoc(quote, escapes, line);
        }
        self.delimited(quote, escapes, line)
    }

    /// A heredoc's content, after its opening `"""` or `'''`, with the closing line's indentation removed.
    fn heredoc(&mut self, quote: char, escapes: bool, line: usize) -> Result<(String, bool)> {
        let close: String = [quote, quote, quote].iter().collect();
        // The rest of the opening line is ignored.
        while let Some(c) = self.bump() {
            if c == '\n' {
                break;
            }
        }
        let mut lines = vec![];
        let mut interpolated = false;
        loop {
            if self.peek().is_none() {
                return Err(self.error(line, "unterminated heredoc"));
            }
            let indent = self.rest().len() - self.rest().trim_start_matches([' ', '\t']).len();
            if self.rest()[indent..].starts_with(&close) {
                self.at += indent + 3;
                let body = lines
                    .iter()
                    .map(|l: &String| l.get(indent.min(l.len() - l.trim_start().len())..).unwrap_or(""))
                    .collect::<Vec<_>>()
                    .join("\n");
                return Ok((body, interpolated));
            }
            let mut current = String::new();
            loop {
                match self.peek() {
                    None => return Err(self.error(line, "unterminated heredoc")),
                    Some('\n') => {
                        self.bump();
                        break;
                    }
                    Some('\\') if escapes => {
                        self.bump();
                        match self.bump() {
                            // A line continuation: the next line may close the heredoc.
                            Some('\n') => break,
                            Some('n') => current.push('\n'),
                            Some('t') => current.push('\t'),
                            Some(other) => current.push(other),
                            None => return Err(self.error(line, "unterminated heredoc")),
                        }
                    }
                    Some('#') if escapes && self.peek_at(1) == Some('{') => {
                        self.at += 2;
                        let start = self.at;
                        self.interpolation(line)?;
                        interpolated = true;
                        current.push_str("#{");
                        current.push_str(&self.text[start..self.at]);
                    }
                    Some(c) => {
                        self.bump();
                        current.push(c);
                    }
                }
            }
            lines.push(current);
        }
    }

    fn sigil(&mut self, line: usize) -> Result<Tok> {
        self.bump(); // ~
        let letter: String = if self.peek().is_some_and(|c| c.is_ascii_uppercase()) {
            self.rest().chars().take_while(char::is_ascii_uppercase).collect()
        } else {
            self.peek().filter(char::is_ascii_lowercase).map(String::from).unwrap_or_default()
        };
        if letter.is_empty() {
            return Ok(Tok::Op("~".into()));
        }
        self.at += letter.len();
        let escapes = letter.chars().all(|c| c.is_ascii_lowercase());
        let Some(open) = self.peek() else {
            return Err(self.error(line, "unterminated sigil"));
        };
        let Some(close) = closing(open) else {
            return Err(self.error(line, &format!("sigil ~{letter} with an unknown delimiter {open:?}")));
        };
        self.bump();
        let content = if (open == '"' || open == '\'') && self.rest().starts_with(&format!("{open}{open}")) {
            self.at += 2;
            self.heredoc(open, escapes, line)?.0
        } else {
            self.delimited(close, escapes, line)?.0
        };
        let modifiers: String = self.rest().chars().take_while(char::is_ascii_alphanumeric).collect();
        self.at += modifiers.len();
        Ok(Tok::Sigil {
            letter,
            content,
            modifiers,
        })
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
                if next == '\\' && let Some(escaped) = self.peek() {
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
        bail!("{}:{line}: unexpected character {c:?}", self.path)
    }
}

/// The tokens of `text`, ending with [`Tok::Eof`].
pub fn tokens(text: &str, path: &str) -> Result<Vec<Token>> {
    let mut lexer = Lexer { text, at: 0, line: 1, path };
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

#[cfg(test)]
mod tests {
    use super::{Tok, tokens};

    fn toks(text: &str) -> Vec<Tok> {
        tokens(text, "t.ex").unwrap().into_iter().map(|t| t.tok).collect()
    }

    #[test]
    fn reads_keys_atoms_sigils_and_heredocs() {
        assert_eq!(
            toks("get \"/\", Page, :home, as: :root # c\n"),
            vec![
                Tok::Ident("get".into()),
                Tok::Str {
                    value: "/".into(),
                    interpolated: false
                },
                Tok::Punct(","),
                Tok::Alias("Page".into()),
                Tok::Punct(","),
                Tok::Atom("home".into()),
                Tok::Punct(","),
                Tok::Key("as".into()),
                Tok::Atom("root".into()),
                Tok::Newline,
                Tok::Eof
            ]
        );
        assert_eq!(
            toks("~w(a b)a"),
            vec![
                Tok::Sigil {
                    letter: "w".into(),
                    content: "a b".into(),
                    modifiers: "a".into()
                },
                Tok::Eof
            ]
        );
        let heredoc = toks("@doc \"\"\"\n  Hello \"there\"\n  \"\"\"\nx");
        assert_eq!(
            heredoc[2],
            Tok::Str {
                value: "Hello \"there\"".into(),
                interpolated: false
            }
        );
        assert_eq!(toks("a :: b")[1], Tok::Op("::".into()));
        assert_eq!(toks("x?: 1")[0], Tok::Key("x?".into()));
        assert_eq!(toks("?a")[0], Tok::Char("?a".into()));
        assert_eq!(toks("\"/#{a <> \"}\"}\"")[0], Tok::Str { value: "/#{a <> \"}\"}".into(), interpolated: true });
        assert_eq!(toks(":\"foo bar\"")[0], Tok::Atom("foo bar".into()));
        assert_eq!(toks("x not in y")[1], Tok::Op("not in".into()));
        assert_eq!(toks("~H\"\"\"\n<div>{@x}</div>\n\"\"\"")[0], Tok::Sigil { letter: "H".into(), content: "<div>{@x}</div>".into(), modifiers: String::new() });
    }
}
