//! Atoms: names, literals and bracketed groups, and a call's arguments.

use super::Expr;
use super::lex::{Kind, Token};
use super::parser::{Arguments, Parser};
use anyhow::{Result, bail};

impl Parser<'_> {
    /// A call's arguments after its `(`, through its `)`; `None` for a form
    /// read as written (`*args`, `**kwargs`, a generator).
    pub(super) fn arguments(&mut self) -> Result<Option<Arguments>> {
        let (mut args, mut kwargs) = (Vec::new(), Vec::new());
        loop {
            if self.peek_op(")") {
                self.position += 1;
                return Ok(Some((args, kwargs)));
            }
            if self.peek_op("*") || self.peek_op("**") {
                return Ok(None);
            }
            let keyword = match (self.peek(), self.tokens.get(self.position + 1)) {
                (
                    Some(Token {
                        kind: Kind::Name, text, ..
                    }),
                    Some(next),
                ) if next.kind == Kind::Op && next.text == "=" => Some(text.clone()),
                _ => None,
            };
            if keyword.is_some() {
                self.position += 2;
            }
            let value = self.expression()?;
            if self.peek_name("for") {
                return Ok(None);
            }
            match keyword {
                Some(name) => kwargs.push((name, value)),
                None => args.push(value),
            }
            if self.peek_op(",") {
                self.position += 1;
            } else if !self.peek_op(")") {
                bail!("{}:{}: expected , or ) in a call", self.path, self.line());
            }
        }
    }

    /// The items of a bracketed sequence after its opening bracket, through
    /// `close`, and whether a comma separated them; `None` for a comprehension
    /// or starred item.
    fn sequence(&mut self, close: &str) -> Result<Option<(Vec<Expr>, bool)>> {
        let mut items = Vec::new();
        let mut comma = false;
        loop {
            if self.peek_op(close) {
                self.position += 1;
                return Ok(Some((items, comma)));
            }
            if self.peek_op("*") || self.peek_op("**") {
                return Ok(None);
            }
            items.push(self.expression()?);
            if self.peek_name("for") {
                return Ok(None);
            }
            if self.peek_op(",") {
                self.position += 1;
                comma = true;
            } else if !self.peek_op(close) {
                bail!("{}:{}: expected , or {close}", self.path, self.line());
            }
        }
    }

    pub(super) fn atom(&mut self) -> Result<Expr> {
        let Some(token) = self.peek().cloned() else {
            bail!("{}:{}: expected an expression", self.path, self.line());
        };
        let from = self.position;
        match &token.kind {
            Kind::Name => {
                self.position += 1;
                Ok(match token.text.as_str() {
                    "True" => Expr::Bool(true),
                    "False" => Expr::Bool(false),
                    "None" => Expr::None,
                    "not" | "await" | "yield" => {
                        self.position = from;
                        self.skip_expression();
                        Expr::Opaque(self.text(from))
                    }
                    _ => Expr::Name(token.text.clone()),
                })
            }
            Kind::Number => {
                self.position += 1;
                Ok(Expr::Number(token.text.clone()))
            }
            Kind::Str { .. } => {
                // Adjacent literals are one string.
                let mut joined = String::new();
                let mut opaque = false;
                while let Some(Token {
                    kind: Kind::Str { text, opaque: o },
                    ..
                }) = self.peek()
                {
                    joined.push_str(text);
                    opaque |= *o;
                    self.position += 1;
                }
                Ok(if opaque { Expr::Opaque(self.text(from)) } else { Expr::Str(joined) })
            }
            Kind::Op => match token.text.as_str() {
                "(" => {
                    self.position += 1;
                    match self.sequence(")")? {
                        Some((mut items, comma)) if items.len() == 1 && !comma => Ok(items.remove(0)),
                        Some((items, _)) => Ok(Expr::Tuple(items)),
                        None => self.opaque_group(from),
                    }
                }
                "[" => {
                    self.position += 1;
                    match self.sequence("]")? {
                        Some((items, _)) => Ok(Expr::List(items)),
                        None => self.opaque_group(from),
                    }
                }
                "{" => {
                    self.position += 1;
                    self.braces(from)
                }
                _ => {
                    self.skip_expression();
                    if self.position == from {
                        bail!("{}:{}: unexpected {:?}", self.path, token.line, token.text);
                    }
                    Ok(Expr::Opaque(self.text(from)))
                }
            },
        }
    }

    fn opaque_group(&mut self, from: usize) -> Result<Expr> {
        self.position = from;
        self.skip_balanced()?;
        Ok(Expr::Opaque(self.text(from)))
    }

    /// A dict or set after its `{`.
    fn braces(&mut self, from: usize) -> Result<Expr> {
        if self.peek_op("}") {
            self.position += 1;
            return Ok(Expr::Dict(Vec::new()));
        }
        if self.peek_op("**") || self.peek_op("*") {
            return self.opaque_group(from);
        }
        let first = self.expression()?;
        if !self.peek_op(":") {
            self.position = from + 1;
            return match self.sequence("}")? {
                Some((items, _)) => Ok(Expr::Set(items)),
                None => self.opaque_group(from),
            };
        }
        let mut pairs = Vec::new();
        let mut key = first;
        loop {
            self.expect(":")?;
            let value = self.expression()?;
            if self.peek_name("for") {
                return self.opaque_group(from);
            }
            pairs.push((key, value));
            if self.peek_op(",") {
                self.position += 1;
            }
            if self.peek_op("}") {
                self.position += 1;
                return Ok(Expr::Dict(pairs));
            }
            if self.peek_op("**") {
                return self.opaque_group(from);
            }
            key = self.expression()?;
        }
    }
}
