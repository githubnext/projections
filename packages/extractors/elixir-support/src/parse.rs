//! Elixir tokens as expressions, with Elixir's operator precedence, calls with
//! and without parentheses, keyword arguments and `do`/`end` blocks, which bind
//! to the outermost call as in Elixir (`if valid?(x) do` gives the block to `if`).

use crate::ast::{Expr, Kind};
use crate::lex::{Tok, Token, tokens};
use anyhow::Result;

/// Words that end a block or begin one of its sections.
const TERMINATORS: [&str; 5] = ["end", "else", "rescue", "catch", "after"];
/// Words that never start an argument.
const RESERVED: [&str; 10] = ["do", "end", "else", "rescue", "catch", "after", "when", "and", "or", "in"];

/// An infix operator's precedence (higher binds tighter) and whether it is right-associative.
fn infix(op: &str) -> Option<(u8, bool)> {
    Some(match op {
        "->" => (1, true),
        "\\\\" | "<-" => (2, false),
        "when" => (3, true),
        "::" => (4, true),
        "|" => (5, true),
        "=>" => (6, true),
        "=" => (7, true),
        "||" | "|||" | "or" => (8, false),
        "&&" | "&&&" | "and" => (9, false),
        "==" | "!=" | "=~" | "===" | "!==" => (10, false),
        "<" | ">" | "<=" | ">=" => (11, false),
        "|>" | "<<<" | ">>>" | "<<~" | "~>>" | "<~" | "~>" | "<~>" => (12, false),
        "in" | "not in" => (13, false),
        "^^^" => (14, false),
        "//" => (15, true),
        "++" | "--" | "+++" | "---" | ".." | "<>" => (16, true),
        "+" | "-" => (17, false),
        "*" | "/" => (18, false),
        "**" => (19, false),
        _ => return None,
    })
}

/// The precedence of `&`'s operand: everything binding tighter than `=>`.
const CAPTURE: u8 = 7;
/// The precedence of an argument: every operator but `->`.
const ARGUMENT: u8 = 2;

struct Parser<'a> {
    text: &'a str,
    path: &'a str,
    tokens: Vec<Token>,
    at: usize,
    /// Where the last consumed token ends.
    end: usize,
    /// Whether a `do` block here belongs to an enclosing call, as while reading a call's arguments without parentheses.
    no_do: bool,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> &Token {
        &self.tokens[self.at]
    }

    fn peek_at(&self, offset: usize) -> &Token {
        &self.tokens[(self.at + offset).min(self.tokens.len() - 1)]
    }

    fn next(&mut self) -> Token {
        let token = self.tokens[self.at].clone();
        if self.at < self.tokens.len() - 1 {
            self.at += 1;
        }
        self.end = token.end;
        token
    }

    fn is_punct(&self, punct: &str) -> bool {
        matches!(&self.peek().tok, Tok::Punct(p) if *p == punct)
    }

    fn is_word(&self, word: &str) -> bool {
        matches!(&self.peek().tok, Tok::Ident(w) if w == word)
    }

    fn eat_punct(&mut self, punct: &str) -> bool {
        if self.is_punct(punct) {
            self.next();
            true
        } else {
            false
        }
    }

    fn newlines(&mut self) {
        while self.peek().tok == Tok::Newline {
            self.next();
        }
    }

    fn error(&self, message: &str) -> anyhow::Error {
        let token = self.peek();
        let found = match &token.tok {
            Tok::Eof => "the end of the file".to_owned(),
            Tok::Newline => "the end of the line".to_owned(),
            _ => format!("`{}`", &self.text[token.start..token.end]),
        };
        crate::SyntaxError::at(self.path, token.line, format!("{message}, found {found}"))
    }

    fn expect_punct(&mut self, punct: &str) -> Result<()> {
        if !self.eat_punct(punct) {
            return Err(self.error(&format!("expected `{punct}`")));
        }
        Ok(())
    }

    fn expr_at(&self, kind: Kind, start: &Token) -> Expr {
        Expr {
            kind,
            line: start.line,
            text: self.text[start.start..self.end.max(start.start)].to_owned(),
        }
    }

    /// Statements up to a terminator (`end`, `else`, ...) or the end of the file, which only the top level may reach.
    fn body(&mut self, top: bool) -> Result<Vec<Expr>> {
        let mut body = vec![];
        loop {
            while matches!(self.peek().tok, Tok::Newline | Tok::Punct(";")) {
                self.next();
            }
            match &self.peek().tok {
                Tok::Eof if top => return Ok(body),
                Tok::Eof => return Err(self.error("expected `end`")),
                Tok::Ident(word) if TERMINATORS.contains(&word.as_str()) => {
                    if top {
                        return Err(self.error("unexpected terminator"));
                    }
                    return Ok(body);
                }
                _ => {}
            }
            body.push(self.statement()?);
            match &self.peek().tok {
                Tok::Newline | Tok::Punct(";") | Tok::Eof => {}
                Tok::Ident(word) if TERMINATORS.contains(&word.as_str()) => {}
                _ => return Err(self.error("expected the end of the statement")),
            }
        }
    }

    /// One statement; a clause's head may list several patterns (`fn a, b -> a end`).
    fn statement(&mut self) -> Result<Expr> {
        let start = self.peek().clone();
        // A clause without patterns: `fn -> ... end`.
        if matches!(&start.tok, Tok::Op(op) if op == "->") {
            self.next();
            self.newlines();
            if !matches!(&self.peek().tok, Tok::Eof) && !self.at_terminator() {
                self.expr(1)?;
            }
            return Ok(self.expr_at(Kind::Other, &start));
        }
        let first = self.expr(1)?;
        if !self.is_punct(",") {
            return Ok(first);
        }
        while self.eat_punct(",") {
            self.newlines();
            self.expr(2)?;
        }
        if !matches!(&self.peek().tok, Tok::Op(op) if op == "->") {
            return Err(self.error("expected `->` after a clause's patterns"));
        }
        self.next();
        self.newlines();
        if !matches!(&self.peek().tok, Tok::Newline | Tok::Eof) && !self.at_terminator() {
            self.expr(1)?;
        }
        Ok(self.expr_at(Kind::Other, &start))
    }

    fn at_terminator(&self) -> bool {
        matches!(&self.peek().tok, Tok::Ident(word) if TERMINATORS.contains(&word.as_str()))
    }

    /// The infix operator at the cursor and how many newlines precede it: a line may start with a binary operator
    /// that continues the one before (`|> Enum.map(...)`), but not with one that is also unary.
    fn infix_here(&self) -> Option<(String, usize)> {
        let mut skip = 0;
        while self.peek_at(skip).tok == Tok::Newline {
            skip += 1;
        }
        let op = match &self.peek_at(skip).tok {
            Tok::Op(op) => op.clone(),
            Tok::Ident(word) if matches!(word.as_str(), "when" | "and" | "or" | "in") => word.clone(),
            _ => return None,
        };
        infix(&op)?;
        if skip > 0 && matches!(op.as_str(), "+" | "-" | "->" | "\\\\" | "<-" | "=" | "..") {
            return None;
        }
        Some((op, skip))
    }

    fn expr(&mut self, min: u8) -> Result<Expr> {
        let start = self.peek().clone();
        let mut left = self.unary()?;
        while let Some((op, skip)) = self.infix_here() {
            let (precedence, right) = infix(&op).unwrap();
            if precedence < min {
                break;
            }
            for _ in 0..=skip {
                self.next();
            }
            self.newlines();
            // A clause's body may be empty before a newline (`:ok ->` then its statements).
            let operand = if op == "->" && (matches!(self.peek().tok, Tok::Eof) || self.at_terminator()) {
                Expr {
                    kind: Kind::Other,
                    line: self.peek().line,
                    text: String::new(),
                }
            } else {
                self.expr(if right { precedence } else { precedence + 1 })?
            };
            left = self.expr_at(
                Kind::Binary {
                    op,
                    left: Box::new(left),
                    right: Box::new(operand),
                },
                &start,
            );
        }
        Ok(left)
    }
}

/// The top-level expressions of the Elixir source `text`, read from `path` (named in errors). Only source that isn't
/// valid Elixir, such as an unterminated string or an unclosed `do` block, is an error.
pub fn parse(text: &str, path: &str) -> Result<Vec<Expr>> {
    let tokens = tokens(text, path)?;
    let mut parser = Parser {
        text,
        path,
        tokens,
        at: 0,
        end: 0,
        no_do: false,
    };
    let body = parser.body(true)?;
    if parser.peek().tok != Tok::Eof {
        return Err(crate::SyntaxError::at(path, parser.peek().line, "unexpected text"));
    }
    Ok(body)
}

mod calls;
mod primary;
#[cfg(test)]
mod tests;
