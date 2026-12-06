//! Elixir tokens as expressions, with Elixir's operator precedence, calls with
//! and without parentheses, keyword arguments and `do`/`end` blocks, which bind
//! to the outermost call as in Elixir (`if valid?(x) do` gives the block to `if`).

use crate::ast::{Arg, Block, Call, Expr, Kind};
use crate::lex::{Tok, Token, tokens};
use anyhow::{Result, bail};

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
        anyhow::anyhow!("{}:{}: {message}, found {found}", self.path, token.line)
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

    fn unary(&mut self) -> Result<Expr> {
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
    fn attribute(&mut self) -> Result<Expr> {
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
    fn starts_argument(&self) -> bool {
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
    fn items(&mut self, close: &str) -> Result<Vec<Arg>> {
        let saved = std::mem::replace(&mut self.no_do, false);
        let items = self.items_inner(close);
        self.no_do = saved;
        items
    }

    fn items_inner(&mut self, close: &str) -> Result<Vec<Arg>> {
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

    fn item(&mut self) -> Result<Arg> {
        if let Tok::Key(key) = &self.peek().tok {
            let key = key.clone();
            self.next();
            self.newlines();
            return Ok(Arg::Pair(key, self.expr(ARGUMENT)?));
        }
        Ok(Arg::Positional(self.expr(ARGUMENT)?))
    }

    /// The arguments of a call without parentheses, up to the end of the line (or a `do`).
    fn bare_arguments(&mut self) -> Result<Vec<Arg>> {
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
    fn block(&mut self) -> Result<Option<Block>> {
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
    fn block_sections(&mut self) -> Result<Block> {
        let body = self.body(false)?;
        let mut sections = vec![];
        loop {
            let Tok::Ident(word) = self.next().tok else { unreachable!("a block's body ends at a terminator") };
            if word == "end" {
                return Ok(Block { body, sections });
            }
            sections.push((word, self.body(false)?));
        }
    }

    /// A call's arguments and block after its name: parenthesized, bare, or none.
    fn call(&mut self, receiver: Option<Box<Expr>>, name: String, start: &Token) -> Result<Expr> {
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

    fn postfix(&mut self) -> Result<Expr> {
        let start = self.peek().clone();
        let expr = self.primary()?;
        self.postfix_of(expr, &start)
    }

    /// `expr` with what follows it: `.` calls and aliases, access (`[key]`) and calls of a call's result.
    fn postfix_of(&mut self, mut expr: Expr, start: &Token) -> Result<Expr> {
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
    fn parenthesized(&mut self) -> Result<Option<Expr>> {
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

    fn primary(&mut self) -> Result<Expr> {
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
                    Some(inner) => return Ok(Expr { text: self.text[start.start..self.end].to_owned(), ..inner }),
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
                        while matches!(&self.peek().tok, Tok::Op(op) if op == ".")
                            && matches!(self.peek_at(1).tok, Tok::Alias(_))
                        {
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
        bail!("{path}:{}: unexpected text", parser.peek().line);
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::parse;
    use crate::ast::{Arg, Kind, keyword};

    #[test]
    fn reads_calls_with_and_without_parentheses_and_their_blocks() {
        let source = r#"
defmodule ShopWeb.Router do
  use ShopWeb, :router

  pipeline :browser do
    plug :accepts, ["html"]
    plug :put_root_layout, html: {ShopWeb.Layouts, :root}
  end

  scope "/", ShopWeb do
    pipe_through [:browser]
    get "/", PageController, :home
    resources "/users", UserController, only: [:index, :show] do
      resources "/posts", PostController
    end
  end

  if Application.compile_env(:shop, :dev_routes) do
    scope "/dev" do
      forward "/mailbox", Plug.Swoosh.MailboxPreview
    end
  else
    get("/x", X, :y)
  end
end
"#;
        let body = parse(source, "router.ex").unwrap();
        assert_eq!(body.len(), 1);
        let (name, args, block) = body[0].call().unwrap();
        assert_eq!(name, "defmodule");
        assert!(matches!(&args[0], Arg::Positional(alias) if alias.alias() == Some("ShopWeb.Router")));
        let statements = &block.unwrap().body;
        assert_eq!(statements.len(), 4);
        let (_, _, pipeline) = statements[1].call().unwrap();
        let plugs = &pipeline.unwrap().body;
        let (_, plug_args, _) = plugs[1].call().unwrap();
        assert!(matches!(&plug_args[1], Arg::Pair(key, value) if key == "html" && matches!(value.kind, Kind::Tuple(_))));
        let (scope, scope_args, scope_block) = statements[2].call().unwrap();
        assert_eq!(scope, "scope");
        assert_eq!(scope_args.len(), 2);
        let routes = &scope_block.unwrap().body;
        let (_, resources_args, nested) = routes[2].call().unwrap();
        let Arg::Pair(_, only) = &resources_args[2] else { panic!() };
        assert_eq!(only.atoms().unwrap(), vec!["index", "show"]);
        assert_eq!(nested.unwrap().body.len(), 1);
        let (condition, condition_args, branches) = statements[3].call().unwrap();
        assert_eq!(condition, "if");
        let Arg::Positional(test) = &condition_args[0] else { panic!() };
        assert_eq!(test.text, "Application.compile_env(:shop, :dev_routes)");
        assert_eq!(branches.unwrap().section("else").unwrap().len(), 1);
    }

    #[test]
    fn reads_schema_modules_with_attributes_operators_and_functions() {
        let source = r#"
defmodule Shop.Accounts.User do
  use Ecto.Schema
  import Ecto.Changeset
  alias Shop.Orders.{Order, Item}

  @primary_key {:id, :binary_id, autogenerate: true}
  @foreign_key_type :binary_id
  @required ~w(email name)a
  @type t :: %__MODULE__{email: String.t() | nil}

  schema "users" do
    field :email, :string
    field :role, Ecto.Enum, values: [:admin, :member], default: :member
    belongs_to :org, Shop.Org, type: :id
    has_many :orders, Order, on_delete: :delete_all
    timestamps(type: :utc_datetime)
  end

  def changeset(user, attrs \\ %{}) do
    user
    |> cast(attrs, @required)
    |> validate_required(@required)
    |> unique_constraint(:email)
  end

  defp check(%{valid?: true} = changeset), do: changeset
  defp other(x) when is_map(x) and not is_nil(x), do: Enum.map(x, fn {k, v} -> {k, v} end)
  def multi(x) do
    case x do
      {:ok, v} ->
        v
      _ -> nil
    end
  end
  def caps, do: &String.upcase/1
end
"#;
        let body = parse(source, "user.ex").unwrap();
        let (_, _, block) = body[0].call().unwrap();
        let statements = &block.unwrap().body;
        let Kind::Attribute { name, value } = &statements[3].kind else { panic!() };
        assert_eq!(name, "primary_key");
        let Kind::Tuple(items) = &value.as_ref().unwrap().kind else { panic!() };
        assert_eq!(keyword(&items[2..], "autogenerate").unwrap().bool(), Some(true));
        let schema = statements.iter().find(|s| s.call().is_some_and(|(n, ..)| n == "schema")).unwrap();
        let (_, args, block) = schema.call().unwrap();
        let Arg::Positional(table) = &args[0] else { panic!() };
        assert_eq!(table.string(), Some("users"));
        let fields = &block.unwrap().body;
        assert_eq!(fields.len(), 5);
        let (_, role, _) = fields[1].call().unwrap();
        assert_eq!(keyword(role, "default").unwrap().atom(), Some("member"));
        let (name, timestamps, _) = fields[4].call().unwrap();
        assert_eq!(name, "timestamps");
        assert_eq!(keyword(timestamps, "type").unwrap().atom(), Some("utc_datetime"));
    }

    #[test]
    fn reports_unbalanced_source_with_its_line() {
        let error = parse("scope \"/\" do\n  get \"/\", A, :b\n", "router.ex").unwrap_err().to_string();
        assert!(error.starts_with("router.ex:3: expected `end`"), "{error}");
        let error = parse("x = \"open\n", "a.ex").unwrap_err().to_string();
        assert!(error.contains("unterminated string"), "{error}");
    }
}
