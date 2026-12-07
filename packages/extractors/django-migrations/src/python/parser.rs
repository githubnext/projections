//! Expressions, read from a logical line's tokens.

use super::lex::{Kind, Token};
use super::{Call, Expr};
use anyhow::{Result, bail};

pub(super) struct Parser<'a> {
    pub(super) tokens: &'a [Token],
    pub(super) position: usize,
    pub(super) source: &'a str,
    pub(super) path: &'a str,
}

/// A call's positional and keyword arguments.
pub(super) type Arguments = (Vec<Expr>, Vec<(String, Expr)>);

impl Parser<'_> {
    pub(super) fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    pub(super) fn peek_op(&self, op: &str) -> bool {
        self.peek().is_some_and(|t| t.kind == Kind::Op && t.text == op)
    }

    pub(super) fn peek_name(&self, name: &str) -> bool {
        self.peek().is_some_and(|t| t.kind == Kind::Name && t.text == name)
    }

    pub(super) fn line(&self) -> usize {
        self.peek().or_else(|| self.tokens.last()).map_or(0, |t| t.line)
    }

    pub(super) fn expect(&mut self, op: &str) -> Result<()> {
        if !self.peek_op(op) {
            let found = self.peek().map_or("the end of the line".to_owned(), |t| format!("{:?}", t.text));
            bail!("{}:{}: expected {op}, found {found}", self.path, self.line());
        }
        self.position += 1;
        Ok(())
    }

    /// The source text from token `from` up to the current position.
    pub(super) fn text(&self, from: usize) -> String {
        let (Some(first), Some(last)) = (self.tokens.get(from), self.tokens.get(self.position.saturating_sub(1))) else {
            return String::new();
        };
        self.source[first.start..last.end].split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// Skips to the end of the current expression: a comma, colon or closing
    /// bracket at this depth, or the end of the line.
    pub(super) fn skip_expression(&mut self) {
        let mut depth = 0usize;
        while let Some(token) = self.peek() {
            if token.kind == Kind::Op {
                match token.text.as_str() {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" if depth == 0 => return,
                    ")" | "]" | "}" => depth -= 1,
                    "," | ":" if depth == 0 => return,
                    _ => {}
                }
            }
            // A lambda's parameters end at its colon, which is part of it.
            if token.kind == Kind::Name && token.text == "lambda" && depth == 0 {
                while self.peek().is_some_and(|t| !(t.kind == Kind::Op && t.text == ":")) {
                    self.position += 1;
                }
            }
            self.position += 1;
        }
    }

    pub(super) fn expression(&mut self) -> Result<Expr> {
        let from = self.position;
        if self.peek_name("lambda") {
            self.skip_expression();
            return Ok(Expr::Opaque(self.text(from)));
        }
        let first = self.unary()?;
        if self.at_expression_end() {
            return Ok(first);
        }
        // `a + b + …`: its operands, as an operations list may be concatenated.
        if self.peek_op("+") {
            let mut operands = vec![first];
            while self.peek_op("+") {
                self.position += 1;
                match self.unary() {
                    Ok(operand) => operands.push(operand),
                    Err(_) => break,
                }
            }
            if self.at_expression_end() && operands.len() > 1 {
                return Ok(Expr::Sum(operands, self.text(from)));
            }
            self.position = from;
        }
        // An operator, a conditional or a comparison: the whole expression is kept as written.
        self.skip_expression();
        Ok(Expr::Opaque(self.text(from)))
    }

    pub(super) fn at_expression_end(&self) -> bool {
        match self.peek() {
            None => true,
            Some(token) => {
                (token.kind == Kind::Op && matches!(token.text.as_str(), "," | ")" | "]" | "}" | ":" | "="))
                    || (token.kind == Kind::Name && token.text == "for")
            }
        }
    }

    pub(super) fn unary(&mut self) -> Result<Expr> {
        if self.peek_op("-")
            && let Some(Token {
                kind: Kind::Number, text, ..
            }) = self.tokens.get(self.position + 1)
        {
            let text = format!("-{text}");
            let start = self.position;
            self.position += 2;
            return self.trailers(Expr::Number(text), start);
        }
        let start = self.position;
        let atom = self.atom()?;
        self.trailers(atom, start)
    }

    /// `expr`, which starts at token `start`, with the attributes, calls and subscripts after it.
    fn trailers(&mut self, mut expr: Expr, start: usize) -> Result<Expr> {
        loop {
            if self.peek_op(".") {
                self.position += 1;
                match self.peek() {
                    Some(Token {
                        kind: Kind::Name, text, ..
                    }) => {
                        expr = Expr::Attribute(Box::new(expr), text.clone());
                        self.position += 1;
                    }
                    _ => bail!("{}:{}: expected a name after .", self.path, self.line()),
                }
            } else if self.peek_op("(") {
                let line = self.line();
                let from = self.position;
                self.position += 1;
                match self.arguments()? {
                    Some((args, kwargs)) => {
                        expr = Expr::Call(Call {
                            function: Box::new(expr),
                            args,
                            kwargs,
                            line,
                        });
                    }
                    None => {
                        // A generator or starred argument: the call is kept as written.
                        self.position = from;
                        self.skip_balanced()?;
                        expr = Expr::Opaque(self.text(start));
                    }
                }
            } else if self.peek_op("[") {
                self.skip_balanced()?;
                expr = Expr::Opaque(self.text(start));
            } else {
                return Ok(expr);
            }
        }
    }

    /// Skips a bracketed group starting at the current opening bracket.
    pub(super) fn skip_balanced(&mut self) -> Result<()> {
        let mut depth = 0usize;
        while let Some(token) = self.peek() {
            if token.kind == Kind::Op {
                match token.text.as_str() {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" => {
                        depth -= 1;
                        if depth == 0 {
                            self.position += 1;
                            return Ok(());
                        }
                    }
                    _ => {}
                }
            }
            self.position += 1;
        }
        bail!("{}:{}: unclosed bracket", self.path, self.line())
    }
}
