//! Comments, string and character literals and numbers.

use super::{Lexer, Piece, Tok, identifier_char};
use anyhow::{Result, bail};

impl Lexer<'_> {
    pub(super) fn line_comment(&mut self) {
        while self.peek(0).is_some_and(|c| c != '\n') {
            self.i += 1;
        }
    }

    /// `/* … */`; Kotlin's nest.
    pub(super) fn block_comment(&mut self) -> Result<()> {
        let line = self.line;
        let mut depth = 0usize;
        loop {
            match (self.peek(0), self.peek(1)) {
                (Some('/'), Some('*')) if depth == 0 || self.kotlin => {
                    depth += 1;
                    self.i += 2;
                }
                (Some('*'), Some('/')) => {
                    depth -= 1;
                    self.i += 2;
                    if depth == 0 {
                        return Ok(());
                    }
                }
                (Some(_), _) => self.advance(1),
                (None, _) => bail!(self.error(line, "unclosed comment")),
            }
        }
    }

    /// Java's octal escape after its first digit.
    fn octal(&mut self, first: char) -> char {
        let mut value = first.to_digit(8).unwrap_or(0);
        while value < 32 && self.peek(0).is_some_and(|d| d.is_digit(8)) {
            value = value * 8 + self.peek(0).and_then(|d| d.to_digit(8)).unwrap_or(0);
            self.i += 1;
        }
        char::from_u32(value).unwrap_or('\u{fffd}')
    }

    /// A `\uXXXX` escape after its `u`.
    fn unicode(&mut self) -> char {
        while self.peek(0) == Some('u') {
            self.i += 1;
        }
        let digits: String = self.chars[self.i..(self.i + 4).min(self.chars.len())].iter().collect();
        self.i += digits.chars().count();
        u32::from_str_radix(&digits, 16).ok().and_then(char::from_u32).unwrap_or('\u{fffd}')
    }

    /// The character an escape sequence after `\` stands for, advancing past it;
    /// none for a text block's line continuation.
    fn escape(&mut self, line: usize) -> Result<Option<char>> {
        let Some(c) = self.peek(0) else {
            bail!(self.error(line, "unclosed literal"));
        };
        self.advance(1);
        Ok(Some(match c {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'b' => '\u{8}',
            'f' => '\u{c}',
            's' => ' ',
            '0'..='7' if !self.kotlin => self.octal(c),
            'u' => self.unicode(),
            '\n' => return Ok(None),
            other => other,
        }))
    }

    /// A character literal inside a template's code, kept as written: its quote or brace is no delimiter.
    fn template_character(&mut self, code: &mut String) -> Result<()> {
        let start = self.i;
        self.character()?;
        self.tokens.pop();
        code.extend(&self.chars[start..self.i]);
        Ok(())
    }

    /// The code of a Kotlin template expression after `${`, as written up to its
    /// closing `}`: it may hold strings, characters and braces of its own.
    fn template(&mut self, line: usize) -> Result<String> {
        let mut depth = 1usize;
        let mut code = String::new();
        self.i += 2;
        loop {
            match self.peek(0) {
                Some('{') => depth += 1,
                Some('}') if depth == 1 => {
                    self.i += 1;
                    return Ok(code);
                }
                Some('}') => depth -= 1,
                Some('"') => {
                    self.string()?;
                    match self.tokens.pop().map(|token| token.tok) {
                        Some(Tok::Str(inner)) => code.push_str(&format!("{inner:?}")),
                        _ => code.push_str("\"…\""),
                    }
                    continue;
                }
                Some('\'') => {
                    self.template_character(&mut code)?;
                    continue;
                }
                Some(_) => {}
                None => bail!(self.error(line, "unclosed string template")),
            }
            code.push(self.chars[self.i]);
            self.advance(1);
        }
    }

    /// A Kotlin `$name` template's name.
    fn template_name(&mut self) -> String {
        let start = self.i + 1;
        self.i = start;
        while self.peek(0).is_some_and(|c| c.is_alphanumeric() || c == '_') {
            self.i += 1;
        }
        self.chars[start..self.i].iter().collect()
    }

    /// Whether the string being read ends here, advancing past its closing quotes.
    fn closes(&mut self, block: bool, value: &mut String) -> bool {
        if !block {
            self.i += 1;
            return true;
        }
        if self.peek(1) != Some('"') || self.peek(2) != Some('"') {
            return false;
        }
        // A raw string or text block may end in quotes: `""""` closes after the first.
        while self.peek(3) == Some('"') {
            value.push('"');
            self.i += 1;
        }
        self.i += 3;
        true
    }

    /// A string: `"…"`, or a Java text block or Kotlin raw string between `"""`.
    pub(super) fn string(&mut self) -> Result<()> {
        let line = self.line;
        let block = self.peek(1) == Some('"') && self.peek(2) == Some('"');
        self.i += if block { 3 } else { 1 };
        // A Kotlin raw string has no escapes; a Java text block has.
        let escapes = !(block && self.kotlin);
        let mut value = String::new();
        let mut pieces = Vec::new();
        loop {
            match self.peek(0) {
                None => bail!(self.error(line, "unclosed string")),
                Some('\n') if !block => bail!(self.error(line, "unclosed string")),
                Some('"') if self.closes(block, &mut value) => break,
                Some('\\') if escapes => {
                    self.i += 1;
                    value.extend(self.escape(line)?);
                }
                Some('$') if self.kotlin && self.peek(1) == Some('{') => {
                    pieces.push(Piece::Text(std::mem::take(&mut value)));
                    pieces.push(Piece::Code(self.template(line)?));
                }
                Some('$') if self.kotlin && self.peek(1).is_some_and(|c| c.is_alphabetic() || c == '_') => {
                    pieces.push(Piece::Text(std::mem::take(&mut value)));
                    pieces.push(Piece::Code(self.template_name()));
                }
                Some(c) => {
                    value.push(c);
                    self.advance(1);
                }
            }
        }
        let value = if block && !self.kotlin { text_block(&value) } else { value };
        if pieces.is_empty() {
            self.push(Tok::Str(value), line);
        } else {
            pieces.push(Piece::Text(value));
            pieces.retain(|piece| *piece != Piece::Text(String::new()));
            self.push(Tok::Template(pieces), line);
        }
        Ok(())
    }

    pub(super) fn character(&mut self) -> Result<()> {
        let line = self.line;
        self.i += 1;
        match self.peek(0) {
            Some('\\') => {
                self.i += 1;
                self.escape(line)?;
            }
            Some('\n') | None => bail!(self.error(line, "unclosed character literal")),
            Some(_) => self.i += 1,
        }
        if self.peek(0) != Some('\'') {
            bail!(self.error(line, "unclosed character literal"));
        }
        self.i += 1;
        self.push(Tok::Char, line);
        Ok(())
    }

    /// A number: decimal, hexadecimal, octal or binary, with `_` separators, a fraction, an exponent and a suffix.
    pub(super) fn number(&mut self) {
        let start = self.i;
        let hex = self.peek(0) == Some('0') && matches!(self.peek(1), Some('x' | 'X'));
        while let Some(c) = self.peek(0) {
            let exponent = if hex { matches!(c, 'p' | 'P') } else { matches!(c, 'e' | 'E') };
            if exponent && matches!(self.peek(1), Some('+' | '-')) {
                self.i += 2;
            } else if identifier_char(c) || (c == '.' && self.peek(1).is_some_and(|d| d.is_ascii_digit())) {
                self.i += 1;
            } else {
                break;
            }
        }
        let text: String = self.chars[start..self.i].iter().collect();
        self.push(Tok::Num(text), self.line);
    }
}

/// A Java text block's content: its opening line dropped, and the indentation
/// its lines share (the closing delimiter's line included) removed, as the
/// compiler does.
fn text_block(value: &str) -> String {
    let body = value.split_once('\n').map_or("", |(_, rest)| rest);
    let lines: Vec<&str> = body.split('\n').collect();
    let last = lines.len() - 1;
    let indent = lines
        .iter()
        .enumerate()
        .filter(|(index, line)| !line.trim().is_empty() || *index == last)
        .map(|(_, line)| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    lines
        .iter()
        .map(|line| line.get(indent..).unwrap_or("").trim_end())
        .collect::<Vec<_>>()
        .join("\n")
}
