//! What an expression starts with (literals, names, brackets, maps and
//! structs) and what follows it (`.` calls and aliases, access, calls of a
//! call's result).

use super::{Parser, RESERVED, infix};
use crate::ast::{Call, Expr, Kind};
use crate::lex::{Tok, Token};
use anyhow::Result;

impl Parser<'_> {
    pub(super) fn postfix(&mut self) -> Result<Expr> {
        let start = self.peek().clone();
        let expr = self.primary()?;
        self.postfix_of(expr, &start)
    }

    /// `expr` with what follows it: `.` calls and aliases, access (`[key]`) and calls of a call's result.
    pub(super) fn postfix_of(&mut self, mut expr: Expr, start: &Token) -> Result<Expr> {
        let start = start.clone();
        loop {
            if matches!(&self.peek().tok, Tok::Op(op) if op == ".") {
                let after = self.peek_at(1).clone();
                match after.tok {
                    Tok::Alias(segment) if matches!(expr.kind, Kind::Alias(_)) => {
                        self.next();
                        self.next();
                        let Kind::Alias(head) = &expr.kind else { unreachable!() };
                        let alias = format!("{head}.{segment}");
                        expr = self.expr_at(Kind::Alias(alias), &start);
                    }
                    Tok::Ident(name) | Tok::Alias(name) => {
                        self.next();
                        self.next();
                        expr = self.call(Some(Box::new(expr)), name, &start)?;
                    }
                    Tok::Punct("(") => {
                        self.next();
                        self.next();
                        let args = self.items(")")?;
                        expr = self.expr_at(
                            Kind::Call(Call {
                                receiver: Some(Box::new(expr)),
                                name: String::new(),
                                args,
                                block: None,
                            }),
                            &start,
                        );
                    }
                    Tok::Punct("{") => {
                        self.next();
                        self.next();
                        self.items("}")?;
                        expr = self.expr_at(Kind::Other, &start);
                    }
                    Tok::Str { .. } | Tok::Atom(_) | Tok::Op(_) => {
                        // `Kernel."name"(...)` and the like.
                        self.next();
                        self.next();
                        if self.is_punct("(") {
                            self.next();
                            self.items(")")?;
                        }
                        expr = self.expr_at(Kind::Other, &start);
                    }
                    _ => return Err(self.error("unexpected `.`")),
                }
            } else if self.is_punct("[") && !self.peek().spaced {
                self.next();
                self.items("]")?;
                expr = self.expr_at(Kind::Other, &start);
            } else if self.is_punct("(") && !self.peek().spaced && matches!(expr.kind, Kind::Call(_)) {
                // `unquote(name)(args)`, which may take a block.
                self.next();
                self.items(")")?;
                self.block()?;
                expr = self.expr_at(Kind::Other, &start);
            } else {
                return Ok(expr);
            }
        }
    }

    /// What parentheses hold, after the `(`, through the `)`: one expression, or `None` for none or several.
    pub(super) fn parenthesized(&mut self) -> Result<Option<Expr>> {
        self.newlines();
        if self.eat_punct(")") {
            return Ok(None);
        }
        let inner = self.statement()?;
        let mut single = true;
        loop {
            while matches!(self.peek().tok, Tok::Newline | Tok::Punct(";")) {
                self.next();
            }
            if self.eat_punct(")") {
                return Ok(single.then_some(inner));
            }
            single = false;
            self.statement()?;
        }
    }

    pub(super) fn primary(&mut self) -> Result<Expr> {
        let start = self.peek().clone();
        let kind = match &start.tok {
            Tok::Number(number) => {
                let number = number.clone();
                self.next();
                Kind::Number(number)
            }
            Tok::Str { value, interpolated } => {
                let kind = Kind::Str {
                    value: value.clone(),
                    interpolated: *interpolated,
                };
                self.next();
                kind
            }
            Tok::Charlist(value) => {
                let kind = Kind::Charlist(value.clone());
                self.next();
                kind
            }
            Tok::Sigil {
                letter,
                content,
                modifiers,
            } => {
                let kind = Kind::Sigil {
                    letter: letter.clone(),
                    content: content.clone(),
                    modifiers: modifiers.clone(),
                };
                self.next();
                kind
            }
            Tok::Atom(atom) => {
                let kind = Kind::Atom(atom.clone());
                self.next();
                kind
            }
            Tok::Char(_) | Tok::Capture(_) => {
                self.next();
                Kind::Other
            }
            Tok::Alias(alias) => {
                let kind = Kind::Alias(alias.clone());
                self.next();
                kind
            }
            // A keyword list without brackets, as after `|` in `%{map | key: value}`.
            Tok::Key(_) => {
                let mut items = vec![self.item()?];
                loop {
                    let mut skip = 1;
                    while self.peek_at(skip).tok == Tok::Newline {
                        skip += 1;
                    }
                    if !(self.is_punct(",") && matches!(self.peek_at(skip).tok, Tok::Key(_))) {
                        break;
                    }
                    self.next();
                    self.newlines();
                    items.push(self.item()?);
                }
                Kind::List(items)
            }
            Tok::Ident(word) => {
                let word = word.clone();
                match word.as_str() {
                    "true" | "false" => {
                        self.next();
                        Kind::Bool(word == "true")
                    }
                    "nil" => {
                        self.next();
                        Kind::Nil
                    }
                    "__MODULE__" => {
                        self.next();
                        Kind::Alias(word)
                    }
                    "fn" => {
                        self.next();
                        let saved = std::mem::replace(&mut self.no_do, false);
                        let body = self.body(false);
                        self.no_do = saved;
                        let body = body?;
                        if !self.is_word("end") {
                            return Err(self.error("expected `end` closing `fn`"));
                        }
                        self.next();
                        Kind::Fn(body)
                    }
                    _ if RESERVED.contains(&word.as_str()) => return Err(self.error("expected an expression")),
                    _ => {
                        self.next();
                        return self.call(None, word, &start);
                    }
                }
            }
            Tok::Punct("(") => {
                self.next();
                let saved = std::mem::replace(&mut self.no_do, false);
                let inner = self.parenthesized();
                self.no_do = saved;
                match inner? {
                    Some(inner) => {
                        return Ok(Expr {
                            text: self.text[start.start..self.end].to_owned(),
                            ..inner
                        });
                    }
                    None => Kind::Other,
                }
            }
            Tok::Punct("[") => {
                self.next();
                Kind::List(self.items("]")?)
            }
            Tok::Punct("{") => {
                self.next();
                Kind::Tuple(self.items("}")?)
            }
            Tok::Punct("%{") => {
                self.next();
                Kind::Map {
                    r#struct: None,
                    entries: self.items("}")?,
                }
            }
            Tok::Punct("%") => {
                self.next();
                let name_start = self.peek().clone();
                let name = match &name_start.tok {
                    Tok::Ident(_) if self.peek_at(1).tok == Tok::Punct("(") => {
                        // `%unquote(name){}`
                        self.next();
                        self.next();
                        self.items(")")?;
                        Kind::Other
                    }
                    Tok::Alias(_) | Tok::Ident(_) => {
                        let mut name = self.text[name_start.start..name_start.end].to_owned();
                        self.next();
                        while matches!(&self.peek().tok, Tok::Op(op) if op == ".") && matches!(self.peek_at(1).tok, Tok::Alias(_)) {
                            self.next();
                            let segment = self.next();
                            name.push('.');
                            name.push_str(&self.text[segment.start..segment.end]);
                        }
                        Kind::Alias(name)
                    }
                    Tok::Op(op) if op == "@" => self.attribute()?.kind,
                    Tok::Op(op) if op == "^" => self.unary()?.kind,
                    _ => return Err(self.error("expected a struct's name")),
                };
                let name = self.expr_at(name, &name_start);
                self.expect_punct("{")?;
                Kind::Map {
                    r#struct: Some(Box::new(name)),
                    entries: self.items("}")?,
                }
            }
            Tok::Punct("<<") => {
                self.next();
                self.items(">>")?;
                Kind::Other
            }
            Tok::Op(op) if op == "..." || op == ".." => {
                self.next();
                Kind::Other
            }
            // An operator named as a function, as in `&>=/2`.
            Tok::Op(op) if infix(op).is_some() && matches!(&self.peek_at(1).tok, Tok::Op(slash) if slash == "/") => {
                self.next();
                Kind::Other
            }
            _ => return Err(self.error("expected an expression")),
        };
        Ok(self.expr_at(kind, &start))
    }
}
