//! Reading patterns and what they hold: text with its escapes, `{$variable :function option=value}` expressions,
//! `{#markup}` and `{/markup}`, and a `.match`'s variants.

use super::cursor::Cursor;
use super::syntax::{Expression, Function, Part, Variant};

impl Cursor {
    /// A pattern: to the end of the source, or, `quoted`, to the `}}` that closes it.
    pub(super) fn pattern(&mut self, quoted: bool) -> Result<Vec<Part>, String> {
        let mut parts = Vec::new();
        let mut text = String::new();
        loop {
            match self.peek() {
                None if quoted => return Err(self.error("a quoted pattern isn't closed with `}}`")),
                None => break,
                Some('}') if quoted && self.peek_next() == Some('}') => {
                    self.expect("}}")?;
                    break;
                }
                Some('}') => return Err(self.error("`}` in text is written `\\}`")),
                Some('{') => {
                    if !text.is_empty() {
                        parts.push(Part::Text(std::mem::take(&mut text)));
                    }
                    parts.push(self.placeholder()?);
                }
                Some('\\') => {
                    self.advance();
                    text.push(self.escaped()?);
                }
                Some(character) => {
                    self.advance();
                    text.push(character);
                }
            }
        }
        if !text.is_empty() {
            parts.push(Part::Text(text));
        }
        Ok(parts)
    }

    /// `{$variable …}`, `{#markup}` or `{/markup}`; markup takes no options and isn't standalone.
    fn placeholder(&mut self) -> Result<Part, String> {
        self.expect("{")?;
        self.skip_space();
        let part = if self.eat("#") {
            Part::Open(self.identifier()?)
        } else if self.eat("/") {
            Part::Close(self.identifier()?)
        } else {
            Part::Expression(self.expression()?)
        };
        self.skip_space();
        self.expect("}")?;
        Ok(part)
    }

    /// `$variable`, then optionally `:function` and its options, each `name=literal`.
    fn expression(&mut self) -> Result<Expression, String> {
        self.expect("$")?;
        let variable = self.name()?;
        self.skip_space();
        if !self.eat(":") {
            return Ok(Expression { variable, function: None });
        }
        let name = self.identifier()?;
        let mut options = Vec::new();
        while self.skip_space() && self.peek().is_some_and(|character| character != '}') {
            let option = self.identifier()?;
            self.skip_space();
            self.expect("=")?;
            self.skip_space();
            options.push((option, self.literal()?));
        }
        Ok(Expression {
            variable,
            function: Some(Function { name, options }),
        })
    }

    /// The `{$variable :function}` after `.input`.
    pub(super) fn declaration(&mut self) -> Result<Expression, String> {
        self.skip_space();
        self.expect("{")?;
        self.skip_space();
        let expression = self.expression()?;
        self.skip_space();
        self.expect("}")?;
        Ok(expression)
    }

    /// One variant of a `.match` on `count` selectors: a key for each, then its quoted pattern.
    pub(super) fn variant(&mut self, count: usize) -> Result<Variant, String> {
        let mut keys = Vec::new();
        while !self.at("{{") {
            if keys.len() == count {
                return Err(self.error(&format!("a variant has more than the {count} keys `.match` selects on")));
            }
            keys.push(if self.eat("*") { None } else { Some(self.literal()?) });
            self.skip_space();
        }
        if keys.len() != count {
            return Err(self.error(&format!("a variant has {} keys, not the {count} `.match` selects on", keys.len())));
        }
        self.expect("{{")?;
        Ok(Variant {
            keys,
            pattern: self.pattern(true)?,
        })
    }
}
