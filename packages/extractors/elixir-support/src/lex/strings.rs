//! Strings, charlists, heredocs and sigils: their content up to the closing
//! delimiter, escapes decoded where Elixir decodes them, interpolation kept as
//! written.

use super::{Lexer, Tok, closing};
use anyhow::Result;

impl Lexer<'_> {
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
