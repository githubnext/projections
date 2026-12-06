//! The constant expressions annotation arguments and constant initializers
//! hold: literals, names, class literals, arrays, nested annotations and string
//! concatenation.

use super::Parser;
use crate::lex::Tok;
use crate::syntax::{Annotation, Expr};
use anyhow::{Result, bail};

/// Kotlin functions that build an array argument: `arrayOf("a", "b")`.
fn array_builder(name: &str) -> bool {
    name == "emptyArray" || name.ends_with("arrayOf") || name.ends_with("ArrayOf")
}

impl Parser<'_> {
    /// A constant expression: a primary, or primaries joined with `+`.
    pub(super) fn expr(&mut self) -> Result<Expr> {
        let first = self.primary()?;
        if !self.at('+') {
            return Ok(first);
        }
        let mut parts = vec![first];
        while self.eat('+') {
            parts.push(self.primary()?);
        }
        Ok(Expr::Concat(parts))
    }

    /// Elements up to `close`, separated by commas.
    fn elements(&mut self, close: char) -> Result<Vec<Expr>> {
        let mut items = Vec::new();
        while !self.eat(close) {
            items.push(self.argument()?);
            if !self.eat(',') && !self.at(close) {
                bail!(self.error(format!("expected `,` or `{close}`")));
            }
        }
        Ok(items)
    }

    /// A bracketed primary: a Java (`{…}`) or Kotlin (`[…]`) array, or a parenthesized expression.
    fn bracketed(&mut self, open: char) -> Result<Expr> {
        self.bump();
        match open {
            '{' => Ok(Expr::Array(self.elements('}')?)),
            '[' => Ok(Expr::Array(self.elements(']')?)),
            _ => {
                let inner = self.expr()?;
                self.expect(')')?;
                Ok(inner)
            }
        }
    }

    fn primary(&mut self) -> Result<Expr> {
        let value = match self.tok().cloned() {
            Some(Tok::Str(text)) => Expr::Str(text),
            Some(Tok::Num(text)) => Expr::Num(text),
            Some(Tok::Char) => Expr::Other,
            Some(Tok::Punct('-')) if matches!(self.tok_at(1), Some(Tok::Num(_))) => {
                self.bump();
                let Some(Tok::Num(text)) = self.tok().cloned() else {
                    unreachable!()
                };
                Expr::Num(format!("-{text}"))
            }
            Some(Tok::Punct('@')) => return Ok(Expr::Annotation(Box::new(self.annotations()?.remove(0)))),
            Some(Tok::Punct(open @ ('{' | '[' | '('))) => return self.bracketed(open),
            Some(Tok::Punct('*')) if self.kotlin => {
                self.bump();
                return self.primary();
            }
            Some(Tok::Ident(_)) => return self.named(),
            _ => bail!(self.error("expected a constant")),
        };
        self.bump();
        Ok(value)
    }

    /// A call after its name: a Kotlin array builder, or a nested annotation written without `@`.
    fn call(&mut self, name: String) -> Result<Expr> {
        if array_builder(&name) {
            self.bump();
            return Ok(Expr::Array(self.elements(')')?));
        }
        let line = self.line();
        let args = self.args()?;
        Ok(Expr::Annotation(Box::new(Annotation {
            name,
            target: None,
            args,
            line,
        })))
    }

    /// A name: a boolean, a constant or enum constant, a class literal, or a call.
    fn named(&mut self) -> Result<Expr> {
        let mut path = self.dotted()?;
        match path.as_slice() {
            [word] if word == "true" || word == "false" => return Ok(Expr::Bool(word == "true")),
            [word] if word == "null" => return Ok(Expr::Other),
            _ => {}
        }
        if path.len() > 1 && path.last().is_some_and(|last| last == "class") {
            path.pop();
            return Ok(Expr::Class(path));
        }
        if self.at(':') && self.at_offset(1, ':') && self.ident_at(2) == Some("class") {
            self.i += 3;
            return Ok(Expr::Class(path));
        }
        if self.at('<') {
            self.skip_angles()?;
        }
        if self.at('(') {
            return self.call(path.join("."));
        }
        Ok(Expr::Path(path))
    }
}
