//! A parser that skims Java and Kotlin source for what a JPA mapping declares:
//! packages, imports, type declarations, their annotations, fields and enum
//! constants. It reads declarations, not statements: method bodies,
//! initializers and other expressions are skipped by balancing brackets, so
//! source it doesn't fully understand still parses.

mod annotations;
mod expr;
mod generics;
mod java;
mod kotlin;
mod types;

use crate::lex::{Tok, Token, lex};
use crate::syntax::{Import, Unit};
use anyhow::{Result, bail};

pub(crate) struct Parser<'a> {
    t: Vec<Token>,
    i: usize,
    path: &'a str,
    kotlin: bool,
}

impl<'a> Parser<'a> {
    fn tok(&self) -> Option<&Tok> {
        self.t.get(self.i).map(|token| &token.tok)
    }

    fn tok_at(&self, offset: usize) -> Option<&Tok> {
        self.t.get(self.i + offset).map(|token| &token.tok)
    }

    fn at_end(&self) -> bool {
        self.i >= self.t.len()
    }

    fn at(&self, c: char) -> bool {
        self.tok() == Some(&Tok::Punct(c))
    }

    fn at_offset(&self, offset: usize, c: char) -> bool {
        self.tok_at(offset) == Some(&Tok::Punct(c))
    }

    fn ident(&self) -> Option<&str> {
        match self.tok() {
            Some(Tok::Ident(name)) => Some(name),
            _ => None,
        }
    }

    fn ident_at(&self, offset: usize) -> Option<&str> {
        match self.tok_at(offset) {
            Some(Tok::Ident(name)) => Some(name),
            _ => None,
        }
    }

    fn at_word(&self, word: &str) -> bool {
        self.ident() == Some(word)
    }

    /// Whether a line break precedes the current token (or the source ended).
    fn at_newline(&self) -> bool {
        self.t.get(self.i).is_none_or(|token| token.newline)
    }

    fn line(&self) -> usize {
        self.t.get(self.i).or_else(|| self.t.last()).map_or(1, |token| token.line)
    }

    fn bump(&mut self) {
        self.i += 1;
    }

    fn eat(&mut self, c: char) -> bool {
        let found = self.at(c);
        if found {
            self.bump();
        }
        found
    }

    fn error(&self, message: impl std::fmt::Display) -> anyhow::Error {
        self.error_at(self.line(), message)
    }

    /// A failure to parse at `line`.
    fn error_at(&self, line: usize, message: impl std::fmt::Display) -> anyhow::Error {
        crate::failure::Unreadable {
            step: "parse",
            path: self.path.to_owned(),
            line,
            message: message.to_string(),
        }
        .into()
    }

    fn expect(&mut self, c: char) -> Result<()> {
        if !self.eat(c) {
            bail!(self.error(format!("expected `{c}`")));
        }
        Ok(())
    }

    fn expect_ident(&mut self) -> Result<String> {
        let name = self.ident().map(str::to_owned).ok_or_else(|| self.error("expected a name"))?;
        self.bump();
        Ok(name)
    }

    /// A dotted name: `jakarta.persistence.Entity`.
    fn dotted(&mut self) -> Result<Vec<String>> {
        let mut path = vec![self.expect_ident()?];
        while self.at('.') && self.ident_at(1).is_some() {
            self.bump();
            path.push(self.expect_ident()?);
        }
        Ok(path)
    }

    /// Skips a bracketed group starting at `(`, `[` or `{`, nested groups included.
    fn skip_group(&mut self) -> Result<()> {
        let line = self.line();
        let mut stack = Vec::new();
        loop {
            let Some(token) = self.tok() else {
                bail!(self.error_at(line, "unclosed bracket"));
            };
            match token {
                Tok::Punct(open @ ('(' | '[' | '{')) => stack.push(match open {
                    '(' => ')',
                    '[' => ']',
                    _ => '}',
                }),
                Tok::Punct(close @ (')' | ']' | '}')) if stack.pop() != Some(*close) => {
                    bail!(self.error(format!("unexpected `{close}`")))
                }
                _ => {}
            }
            self.bump();
            if stack.is_empty() {
                return Ok(());
            }
        }
    }

    /// Skips type parameters or arguments starting at `<`; a `->` inside isn't a closing bracket.
    fn skip_angles(&mut self) -> Result<()> {
        let mut depth = 0usize;
        loop {
            match self.tok() {
                None => bail!(self.error("unclosed `<`")),
                Some(Tok::Punct('<')) => depth += 1,
                Some(Tok::Punct('>')) => depth -= 1,
                Some(Tok::Punct('-')) if self.at_offset(1, '>') => self.bump(),
                Some(Tok::Punct('(' | '[' | '{')) => {
                    self.skip_group()?;
                    continue;
                }
                _ => {}
            }
            self.bump();
            if depth == 0 {
                return Ok(());
            }
        }
    }

    fn imports(&mut self) -> Result<Vec<Import>> {
        let mut imports = Vec::new();
        while self.at_word("import") {
            self.bump();
            if !self.kotlin && self.at_word("static") {
                self.bump();
            }
            let path = self.dotted()?.join(".");
            let wildcard = self.at('.') && self.at_offset(1, '*');
            if wildcard {
                self.i += 2;
            }
            let alias = if self.kotlin && self.at_word("as") && !self.at_newline() {
                self.bump();
                Some(self.expect_ident()?)
            } else {
                None
            };
            self.eat(';');
            imports.push(Import { path, wildcard, alias });
        }
        Ok(imports)
    }

    fn unit(&mut self) -> Result<Unit> {
        // Kotlin's file annotations (`@file:JvmName("…")`) come before the package.
        while self.kotlin && self.at('@') && self.ident_at(1) == Some("file") {
            self.annotations()?;
        }
        let package = if self.at_word("package") {
            self.bump();
            let package = self.dotted()?.join(".");
            self.eat(';');
            package
        } else {
            String::new()
        };
        let imports = self.imports()?;
        let (types, properties) = if self.kotlin {
            self.kotlin_top()?
        } else {
            (self.java_top()?, vec![])
        };
        Ok(Unit {
            package,
            imports,
            types,
            properties,
            kotlin: self.kotlin,
        })
    }
}

/// Parses one Java (`kotlin` false) or Kotlin source file.
pub fn parse(source: &str, path: &str, kotlin: bool) -> Result<Unit> {
    let mut parser = Parser {
        t: lex(source, path, kotlin)?,
        i: 0,
        path,
        kotlin,
    };
    parser.unit()
}

#[cfg(test)]
mod tests;
