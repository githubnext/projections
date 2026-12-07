//! Strings, charlists, heredocs and sigils: their content up to the closing
//! delimiter, escapes decoded where Elixir decodes them, interpolation kept as
//! written.

use super::{Lexer, Tok, closing};
use anyhow::Result;

impl Lexer<'_> {
    /// The character an escape stands for, after its `\\` and `escaped`: Elixir's single-letter escapes, `\\xHH`,
    /// `\\uHHHH` and `\\u{H...}`; any other character stands for itself.
    pub(super) fn escape(&mut self, escaped: char, line: usize) -> Result<char> {
        let hex = |lexer: &mut Self, digits: &str| {
            u32::from_str_radix(digits, 16)
                .ok()
                .and_then(char::from_u32)
                .ok_or_else(|| lexer.error(line, &format!("invalid escape \\{escaped}{digits}")))
        };
        Ok(match escaped {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            '0' => '\0',
            'a' => '\u{7}',
            'b' => '\u{8}',
            'd' => '\u{7f}',
            'e' => '\u{1b}',
            'f' => '\u{c}',
            's' => ' ',
            'v' => '\u{b}',
            'x' => {
                let digits: String = self.rest().chars().take(2).take_while(char::is_ascii_hexdigit).collect();
                self.at += digits.len();
                hex(self, &digits)?
            }
            'u' if self.peek() == Some('{') => {
                let digits: String = self.rest()[1..].chars().take_while(char::is_ascii_hexdigit).collect();
                if self.rest()[1 + digits.len()..].starts_with('}') {
                    self.at += digits.len() + 2;
                }
                hex(self, &digits)?
            }
            'u' => {
                let digits: String = self.rest().chars().take(4).take_while(char::is_ascii_hexdigit).collect();
                self.at += digits.len();
                hex(self, &digits)?
            }
            other => other,
        })
    }

    /// Skips an interpolation's `#{...}`, the cursor after its `#{`, with the strings and braces inside it.
    pub(super) fn interpolation(&mut self, line: usize) -> Result<()> {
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
    pub(super) fn delimited(&mut self, close: char, escapes: bool, line: usize) -> Result<(String, bool)> {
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
                if escaped != '\n' {
                    let decoded = self.escape(escaped, line)?;
                    value.push(decoded);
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
    pub(super) fn quoted(&mut self, quote: char, escapes: bool, line: usize) -> Result<(String, bool)> {
        let triple: String = [quote, quote].iter().collect();
        if self.rest().starts_with(&triple) {
            self.at += 2;
            return self.heredoc(quote, escapes, line);
        }
        self.delimited(quote, escapes, line)
    }

    /// A heredoc's content, after its opening `"""` or `'''`, with the closing line's indentation removed.
    pub(super) fn heredoc(&mut self, quote: char, escapes: bool, line: usize) -> Result<(String, bool)> {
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
                            Some(escaped) => {
                                let decoded = self.escape(escaped, line)?;
                                current.push(decoded);
                            }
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

    pub(super) fn sigil(&mut self, line: usize) -> Result<Tok> {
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
}
