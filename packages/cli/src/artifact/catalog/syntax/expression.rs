//! The parts of a message's expressions as `messageformat`'s `parseMessage` reads them: expressions and markup, their
//! options and attributes, values, literals and names.

use std::collections::HashSet;

use super::validate::{Expression, Value};
use super::{BIDI, Parsed, Parser, Space, SyntaxError, is_name_char};

impl Parser {
    /// An expression, or markup (`None`) where `markup` allows it.
    pub(super) fn expression(&mut self, markup: bool) -> Parsed<Option<Expression>> {
        let start = self.pos;
        self.pos += 1;
        self.space(Space::Optional)?;
        let arg = self.value(false)?;
        if arg.is_some() {
            self.space(Space::RequiredUnless("}"))?;
        }
        let mut function = None;
        let mut markup_kind = None;
        match self.peek() {
            Some('@' | '}') => {}
            Some(':') => {
                self.pos += 1;
                self.identifier()?;
                function = Some(self.options()?);
            }
            Some(sigil @ ('#' | '/')) => {
                if arg.is_some() || !markup {
                    return Err(self.error("parse-error"));
                }
                self.pos += 1;
                self.identifier()?;
                self.options()?;
                markup_kind = Some(sigil);
            }
            _ => return Err(self.error("parse-error")),
        }
        self.attributes()?;
        // Open markup that closes itself: `{#icon/}`.
        if markup_kind == Some('#') && self.peek() == Some('/') {
            self.pos += 1;
        }
        self.expect("}", true)?;
        if let Some(option_variables) = function {
            return Ok(Some(Expression {
                arg,
                function: true,
                option_variables,
            }));
        } else if markup_kind.is_some() {
            return Ok(None);
        } else if arg.is_none() {
            return Err(SyntaxError {
                kind: "empty-token",
                at: start,
            });
        }
        Ok(Some(Expression {
            arg,
            function: false,
            option_variables: Vec::new(),
        }))
    }

    /// A function's or markup's options, with leading whitespace: the variables they name.
    pub(super) fn options(&mut self) -> Parsed<Vec<String>> {
        self.space(Space::RequiredUnless("/}"))?;
        let mut names = HashSet::new();
        let mut variables = Vec::new();
        while let Some(next) = self.peek() {
            if matches!(next, '@' | '/' | '}') {
                break;
            }
            let start = self.pos;
            if !names.insert(self.identifier()?) {
                return Err(SyntaxError {
                    kind: "duplicate-option-name",
                    at: start,
                });
            }
            self.space(Space::Optional)?;
            self.expect("=", true)?;
            self.space(Space::Optional)?;
            if let Some(Value::Variable(name)) = self.value(true)? {
                variables.push(name);
            }
            self.space(Space::RequiredUnless("/}"))?;
        }
        Ok(variables)
    }

    pub(super) fn attributes(&mut self) -> Parsed<()> {
        let mut names = HashSet::new();
        while self.peek() == Some('@') {
            let start = self.pos;
            self.pos += 1;
            if !names.insert(self.identifier()?) {
                return Err(SyntaxError {
                    kind: "duplicate-attribute",
                    at: start,
                });
            }
            self.space(Space::RequiredUnless("=/}"))?;
            if self.peek() == Some('=') {
                self.pos += 1;
                self.space(Space::Optional)?;
                self.literal(true)?;
                self.space(Space::RequiredUnless("/}"))?;
            }
        }
        Ok(())
    }

    pub(super) fn escape(&mut self) -> Parsed<()> {
        if !matches!(self.after(1), Some('\\' | '{' | '|' | '}')) {
            return Err(self.error("bad-escape"));
        }
        self.pos += 2;
        Ok(())
    }

    pub(super) fn text(&mut self) -> Parsed<()> {
        while let Some(c) = self.peek() {
            match c {
                '\\' => self.escape()?,
                '{' | '}' => break,
                _ => self.pos += 1,
            }
        }
        Ok(())
    }

    /// A value, where `required`; else `None` when there is none.
    pub(super) fn value(&mut self, required: bool) -> Parsed<Option<Value>> {
        if self.peek() == Some('$') {
            return self.variable().map(|name| Some(Value::Variable(name)));
        }
        Ok(self.literal(required)?.map(|_| Value::Literal))
    }

    pub(super) fn variable(&mut self) -> Parsed<String> {
        self.pos += 1;
        self.name()
    }

    /// A literal, quoted or unquoted, as its text (a variant's key); where not `required`, `None` when there is none.
    pub(super) fn literal(&mut self, required: bool) -> Parsed<Option<String>> {
        if self.peek() == Some('|') {
            return self.quoted_literal().map(Some);
        }
        let start = self.pos;
        if self.skip(is_name_char) {
            Ok(Some(self.source[start..self.pos].iter().collect()))
        } else if required {
            Err(self.error("empty-token"))
        } else {
            Ok(None)
        }
    }

    pub(super) fn quoted_literal(&mut self) -> Parsed<String> {
        self.pos += 1;
        let mut text = String::new();
        while let Some(c) = self.peek() {
            match c {
                '\\' => {
                    text.push(self.after(1).unwrap_or_default());
                    self.escape()?;
                }
                '|' => {
                    self.pos += 1;
                    return Ok(text);
                }
                _ => {
                    text.push(c);
                    self.pos += 1;
                }
            }
        }
        Err(self.error("missing-syntax"))
    }

    pub(super) fn identifier(&mut self) -> Parsed<String> {
        let name = self.name()?;
        if self.peek() == Some(':') {
            self.pos += 1;
            return Ok(format!("{name}:{}", self.name()?));
        }
        Ok(name)
    }

    pub(super) fn name(&mut self) -> Parsed<String> {
        let start = self.pos;
        self.skip(|c| BIDI.contains(&c));
        let name_start = self.pos;
        let named = self.skip(is_name_char);
        if !named || matches!(self.source[name_start], '-' | '.' | '0'..='9') {
            self.pos = start;
            return Err(self.error("empty-token"));
        }
        let name = self.source[name_start..self.pos].iter().collect();
        self.skip(|c| BIDI.contains(&c));
        Ok(name)
    }
}
