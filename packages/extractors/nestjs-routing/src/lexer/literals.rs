//! Strings, template literals and regular expression literals, each read as one token.

use super::Lexer;
use anyhow::{Result, bail};

impl Lexer {
    /// Reads the string the quote `quote` opens, returning its value.
    pub(super) fn string(&mut self, quote: char) -> Result<String> {
        let line = self.line;
        self.at += 1;
        let mut value = String::new();
        loop {
            match self.peek(0) {
                None | Some('\n') => bail!("line {line}: a string never ends"),
                Some(c) if c == quote => {
                    self.at += 1;
                    return Ok(value);
                }
                Some('\\') => value.extend(self.escape()),
                Some(c) => {
                    value.push(c);
                    self.at += 1;
                }
            }
        }
    }

    /// Reads the template literal at the backtick: a template token, with its value when it has no substitutions.
    pub(super) fn template(&mut self) -> Result<(super::Kind, Option<String>)> {
        let line = self.line;
        self.at += 1;
        let mut value = String::new();
        let mut substitutions = false;
        loop {
            match (self.peek(0), self.peek(1)) {
                (None, _) => bail!("line {line}: a template literal never ends"),
                (Some('`'), _) => {
                    self.at += 1;
                    return Ok((super::Kind::Template, (!substitutions).then_some(value)));
                }
                (Some('\\'), _) => value.extend(self.escape()),
                (Some('$'), Some('{')) => {
                    substitutions = true;
                    self.at += 2;
                    self.substitution()?;
                }
                (Some(c), _) => {
                    if c == '\n' {
                        self.line += 1;
                    }
                    value.push(c);
                    self.at += 1;
                }
            }
        }
    }

    /// Skips a template literal's `${…}` substitution, past the `}` that closes it, with the strings, templates and
    /// comments in it.
    fn substitution(&mut self) -> Result<()> {
        let line = self.line;
        let mut depth = 0usize;
        loop {
            match (self.peek(0), self.peek(1)) {
                (None, _) => bail!("line {line}: a template literal's substitution never ends"),
                (Some('}'), _) if depth == 0 => {
                    self.at += 1;
                    return Ok(());
                }
                (Some('}'), _) => {
                    depth -= 1;
                    self.at += 1;
                }
                (Some('{'), _) => {
                    depth += 1;
                    self.at += 1;
                }
                (Some(quote @ ('\'' | '"')), _) => {
                    self.string(quote)?;
                }
                (Some('`'), _) => {
                    self.template()?;
                }
                (Some('/'), Some('/')) => self.skip_line_comment(),
                (Some('/'), Some('*')) => self.skip_block_comment()?,
                (Some(c), _) => {
                    if c == '\n' {
                        self.line += 1;
                    }
                    self.at += 1;
                }
            }
        }
    }

    /// Reads the escape sequence at the backslash, returning the character it stands for (none for a line
    /// continuation). Only what a path or name could hold matters, so an unknown escape stands for its character.
    fn escape(&mut self) -> Option<char> {
        self.at += 1;
        let c = self.peek(0)?;
        self.at += 1;
        match c {
            'n' => Some('\n'),
            't' => Some('\t'),
            'r' => Some('\r'),
            'b' => Some('\u{8}'),
            'f' => Some('\u{c}'),
            'v' => Some('\u{b}'),
            '0' => Some('\0'),
            'x' => self.hex(2),
            'u' if self.peek(0) == Some('{') => {
                self.at += 1;
                let digits: String = std::iter::from_fn(|| {
                    let digit = self.peek(0).filter(char::is_ascii_hexdigit)?;
                    self.at += 1;
                    Some(digit)
                })
                .collect();
                if self.peek(0) == Some('}') {
                    self.at += 1;
                }
                u32::from_str_radix(&digits, 16).ok().and_then(char::from_u32)
            }
            'u' => self.hex(4),
            '\r' => {
                if self.peek(0) == Some('\n') {
                    self.at += 1;
                }
                self.line += 1;
                None
            }
            '\n' | '\u{2028}' | '\u{2029}' => {
                self.line += 1;
                None
            }
            other => Some(other),
        }
    }

    fn hex(&mut self, digits: usize) -> Option<char> {
        let text: String = self.chars.get(self.at..self.at + digits)?.iter().collect();
        let code = u32::from_str_radix(&text, 16).ok()?;
        self.at += digits;
        char::from_u32(code)
    }

    /// Reads the regular expression literal at the `/`, with its flags; false, reading nothing, when no `/` closes it
    /// on its line, so the `/` is a division after all.
    pub(super) fn regex(&mut self) -> bool {
        let mut at = self.at + 1;
        let mut class = false;
        loop {
            match self.chars.get(at) {
                None | Some('\n') => return false,
                Some('\\') => at += 1,
                Some('[') => class = true,
                Some(']') => class = false,
                Some('/') if !class => break,
                _ => {}
            }
            at += 1;
        }
        at += 1;
        while self.chars.get(at).is_some_and(|c| c.is_ascii_alphabetic()) {
            at += 1;
        }
        self.at = at;
        true
    }
}
