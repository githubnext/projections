//! Reading a message's source one character at a time: whitespace, names and literals, as MessageFormat 2 spells them.

/// A position in a message's source.
pub(super) struct Cursor {
    chars: Vec<char>,
    at: usize,
}

/// Whether `character` is MessageFormat 2's whitespace.
fn space(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\r' | '\n' | '\u{3000}')
}

/// Whether `character` may start a name: a letter or `_`.
fn name_start(character: char) -> bool {
    character.is_alphabetic() || character == '_'
}

/// Whether `character` may continue a name: a letter, a digit, `_`, `-` or `.`.
fn name_char(character: char) -> bool {
    name_start(character) || character.is_ascii_digit() || matches!(character, '-' | '.')
}

/// Whether `character` may be in an unquoted literal: a name's characters, or a number's (`+`).
fn literal_char(character: char) -> bool {
    name_char(character) || character == '+'
}

impl Cursor {
    pub(super) fn new(source: &str) -> Cursor {
        Cursor {
            chars: source.chars().collect(),
            at: 0,
        }
    }

    pub(super) fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    /// The next character, stepping past it; none at the end, where the cursor stays.
    pub(super) fn advance(&mut self) -> Option<char> {
        let next = self.peek();
        if next.is_some() {
            self.at += 1;
        }
        next
    }

    /// Whether the source continues with all of `prefix`.
    pub(super) fn at(&self, prefix: &str) -> bool {
        let prefix: Vec<char> = prefix.chars().collect();
        self.chars.get(self.at..self.at + prefix.len()) == Some(prefix.as_slice())
    }

    /// Steps past `prefix` when the source continues with it.
    pub(super) fn eat(&mut self, prefix: &str) -> bool {
        let found = self.at(prefix);
        if found {
            self.at += prefix.chars().count();
        }
        found
    }

    pub(super) fn expect(&mut self, prefix: &str) -> Result<(), String> {
        if self.eat(prefix) {
            Ok(())
        } else {
            Err(self.error(&format!("expected `{prefix}`")))
        }
    }

    /// Steps past whitespace, saying whether there was any.
    pub(super) fn skip_space(&mut self) -> bool {
        let skipped = self.chars[self.at..].iter().take_while(|character| space(**character)).count();
        self.at += skipped;
        skipped > 0
    }

    pub(super) fn done(&self) -> bool {
        self.at >= self.chars.len()
    }

    /// Only whitespace is left.
    pub(super) fn finish(&mut self) -> Result<(), String> {
        self.skip_space();
        if self.done() {
            Ok(())
        } else {
            Err(self.error("unexpected text after the message"))
        }
    }

    /// What is wrong, and where.
    pub(super) fn error(&self, problem: &str) -> String {
        format!("{problem} at character {}", self.at + 1)
    }

    pub(super) fn name(&mut self) -> Result<String, String> {
        if !self.peek().is_some_and(name_start) {
            return Err(self.error("expected a name"));
        }
        let mut name = String::new();
        while let Some(character) = self.peek().filter(|&character| name_char(character)) {
            name.push(character);
            self.at += 1;
        }
        Ok(name)
    }

    /// A name with an optional namespace: `kit:list`.
    pub(super) fn identifier(&mut self) -> Result<String, String> {
        let mut identifier = self.name()?;
        if self.eat(":") {
            identifier.push(':');
            identifier.push_str(&self.name()?);
        }
        Ok(identifier)
    }

    /// A literal: quoted (`| → |`, with `\|` and `\\`) or unquoted (`code`, `false`).
    pub(super) fn literal(&mut self) -> Result<String, String> {
        if !self.eat("|") {
            let mut literal = String::new();
            while let Some(character) = self.peek().filter(|&character| literal_char(character)) {
                literal.push(character);
                self.at += 1;
            }
            return if literal.is_empty() {
                Err(self.error("expected a literal"))
            } else {
                Ok(literal)
            };
        }
        let mut literal = String::new();
        loop {
            match self.advance() {
                Some('|') => return Ok(literal),
                Some('\\') => literal.push(self.escaped()?),
                Some(character) => literal.push(character),
                None => return Err(self.error("a quoted literal isn't closed with `|`")),
            }
        }
    }

    /// The character after a `\`: one of `\`, `{`, `|` and `}`.
    pub(super) fn escaped(&mut self) -> Result<char, String> {
        match self.advance() {
            Some(character @ ('\\' | '{' | '|' | '}')) => Ok(character),
            _ => Err(self.error("`\\` escapes only `\\`, `{`, `|` and `}`")),
        }
    }
}
