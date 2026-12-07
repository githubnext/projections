//! Calls, their arguments and blocks, and the prefix operators and module
//! attributes that read like calls.

use super::{ARGUMENT, CAPTURE, Parser, RESERVED};
use crate::ast::{Arg, Block, Call, Expr, Kind};
use crate::lex::{Tok, Token};
use anyhow::Result;

impl Parser<'_> {
    pub(super) fn unary(&mut self) -> Result<Expr> {
        let start = self.peek().clone();
        let op = match &start.tok {
            Tok::Op(_) if matches!(&self.peek_at(1).tok, Tok::Op(slash) if slash == "/") => return self.postfix(),
            Tok::Op(op) if matches!(op.as_str(), "-" | "+" | "!" | "^" | "&" | "~~~") => op.clone(),
            Tok::Ident(word) if word == "not" => word.clone(),
            Tok::Op(op) if op == "@" => {
                let attribute = self.attribute()?;
                return self.postfix_of(attribute, &start);
            }
            _ => return self.postfix(),
        };
        self.next();
        let operand = if op == "&" { self.expr(CAPTURE)? } else { self.unary()? };
        Ok(self.expr_at(
            Kind::Unary {
                op,
                operand: Box::new(operand),
            },
            &start,
        ))
    }

    /// `@name`, or `@name value` when a value follows on its line.
    pub(super) fn attribute(&mut self) -> Result<Expr> {
        let start = self.next();
        let Tok::Ident(name) = self.next().tok else {
            return Err(self.error("expected a module attribute's name"));
        };
        let value = if self.starts_argument() {
            let saved = std::mem::replace(&mut self.no_do, true);
            let value = self.expr(ARGUMENT);
            self.no_do = saved;
            Some(Box::new(value?))
        } else if self.is_punct("(") && !self.peek().spaced {
            self.next();
            self.newlines();
            let value = self.expr(ARGUMENT)?;
            self.newlines();
            self.expect_punct(")")?;
            Some(Box::new(value))
        } else {
            None
        };
        Ok(self.expr_at(Kind::Attribute { name, value }, &start))
    }

    /// Whether the token at the cursor begins an argument of a call without parentheses: it is spaced from the
    /// name, on the same line, and can begin an expression without being a binary operator.
    pub(super) fn starts_argument(&self) -> bool {
        let token = self.peek();
        if !token.spaced {
            return false;
        }
        match &token.tok {
            Tok::Ident(word) => !RESERVED.contains(&word.as_str()),
            Tok::Op(op) => match op.as_str() {
                "@" | "!" | "^" | "&" | "..." | "~~~" => true,
                // `f -1` passes -1; `f - 1` subtracts.
                "-" | "+" => !self.peek_at(1).spaced && !matches!(self.peek_at(1).tok, Tok::Newline | Tok::Eof),
                _ => false,
            },
            Tok::Punct(p) => matches!(*p, "(" | "[" | "{" | "%{" | "%" | "<<"),
            Tok::Newline | Tok::Eof => false,
            _ => true,
        }
    }

    /// Arguments up to `close`, each a keyword pair or an expression.
    pub(super) fn items(&mut self, close: &str) -> Result<Vec<Arg>> {
        let saved = std::mem::replace(&mut self.no_do, false);
        let items = self.items_inner(close);
        self.no_do = saved;
        items
    }

    pub(super) fn items_inner(&mut self, close: &str) -> Result<Vec<Arg>> {
        let mut items = vec![];
        loop {
            self.newlines();
            if self.eat_punct(close) {
                return Ok(items);
            }
            items.push(self.item()?);
            self.newlines();
            if !self.eat_punct(",") {
                self.expect_punct(close)?;
                return Ok(items);
            }
        }
    }

    pub(super) fn item(&mut self) -> Result<Arg> {
        if let Tok::Key(key) = &self.peek().tok {
            let key = key.clone();
            self.next();
            self.newlines();
            return Ok(Arg::Pair(key, self.expr(ARGUMENT)?));
        }
        Ok(Arg::Positional(self.expr(ARGUMENT)?))
    }

    /// The arguments of a call without parentheses, up to the end of the line (or a `do`).
    pub(super) fn bare_arguments(&mut self) -> Result<Vec<Arg>> {
        let saved = std::mem::replace(&mut self.no_do, true);
        let mut args = vec![];
        let result = loop {
            match self.item() {
                Ok(item) => args.push(item),
                Err(error) => break Err(error),
            }
            if !self.eat_punct(",") {
                break Ok(());
            }
            self.newlines();
        };
        self.no_do = saved;
        result.map(|()| args)
    }

    /// The `do`/`end` block at the cursor, if this call may take it.
    pub(super) fn block(&mut self) -> Result<Option<Block>> {
        if self.no_do || !self.is_word("do") {
            return Ok(None);
        }
        self.next();
        let saved = std::mem::replace(&mut self.no_do, false);
        let result = self.block_sections();
        self.no_do = saved;
        result.map(Some)
    }

    /// A block's statements and sections, after its `do`, through its `end`.
    pub(super) fn block_sections(&mut self) -> Result<Block> {
        let body = self.body(false)?;
        let mut sections = vec![];
        loop {
            let Tok::Ident(word) = self.next().tok else {
                unreachable!("a block's body ends at a terminator")
            };
            if word == "end" {
                return Ok(Block { body, sections });
            }
            sections.push((word, self.body(false)?));
        }
    }

    /// A call's arguments and block after its name: parenthesized, bare, or none.
    pub(super) fn call(&mut self, receiver: Option<Box<Expr>>, name: String, start: &Token) -> Result<Expr> {
        let mut args = if self.is_punct("(") && !self.peek().spaced {
            self.next();
            self.items(")")?
        } else if self.starts_argument() {
            self.bare_arguments()?
        } else if self.is_word("do") && !self.no_do {
            vec![]
        } else if receiver.is_none() {
            return Ok(self.expr_at(Kind::Var(name), start));
        } else {
            vec![]
        };
        let mut block = self.block()?;
        // `do:` and `else:` keywords are a block written inline.
        if block.is_none() && args.iter().any(|arg| matches!(arg, Arg::Pair(key, _) if key == "do")) {
            let mut inline = Block {
                body: vec![],
                sections: vec![],
            };
            args.retain(|arg| match arg {
                Arg::Pair(key, value) if key == "do" => {
                    inline.body.push(value.clone());
                    false
                }
                Arg::Pair(key, value) if matches!(key.as_str(), "else" | "rescue" | "catch" | "after") => {
                    inline.sections.push((key.clone(), vec![value.clone()]));
                    false
                }
                _ => true,
            });
            block = Some(inline);
        }
        Ok(self.expr_at(
            Kind::Call(Call {
                receiver,
                name,
                args,
                block,
            }),
            start,
        ))
    }
}
