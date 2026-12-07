//! A list comprehension's clauses: `for` names `in` an iterable, and `if`
//! conditions that compare two expressions; others are kept as written.

use super::lex::{Kind, Token};
use super::parser::Parser;
use super::{Clause, Comparison, Condition, Expr, Target};

impl Parser<'_> {
    /// A comprehension's clauses from its first `for`, through `close`; `None`
    /// for one read as written (`async for`, a target other than names).
    pub(super) fn clauses(&mut self, close: &str) -> Option<Vec<Clause>> {
        let mut clauses = Vec::new();
        loop {
            if self.peek_op(close) {
                self.position += 1;
                return Some(clauses);
            }
            if self.peek_name("for") {
                self.position += 1;
                let target = self.target()?;
                if !self.peek_name("in") {
                    return None;
                }
                self.position += 1;
                let iterable = self.clause_part(close);
                clauses.push(Clause::For(target, iterable));
            } else if self.peek_name("if") {
                self.position += 1;
                clauses.push(Clause::If(self.condition(close)));
            } else {
                return None;
            }
        }
    }

    /// What a `for` binds: `name` (or `(name)`), or the names it unpacks
    /// each item into (`a, b`, `(a, b)`, `(a,)`); `None` for another target.
    fn target(&mut self) -> Option<Target> {
        let bracketed = self.peek_op("(");
        if bracketed {
            self.position += 1;
        }
        let mut names = Vec::new();
        let mut comma = false;
        while let Some(Token {
            kind: Kind::Name, text, ..
        }) = self.peek()
        {
            if text == "in" {
                break;
            }
            names.push(text.clone());
            self.position += 1;
            if !self.peek_op(",") {
                break;
            }
            self.position += 1;
            comma = true;
        }
        if bracketed {
            if !self.peek_op(")") {
                return None;
            }
            self.position += 1;
        }
        match (names.len(), comma) {
            (0, _) => None,
            (1, false) => names.pop().map(Target::Name),
            _ => Some(Target::Unpack(names)),
        }
    }

    /// Whether the position is at the end of a comprehension's clause: its
    /// next `for` or `if`, or its closing bracket.
    fn at_clause_end(&self, close: &str) -> bool {
        self.peek_name("for") || self.peek_name("if") || self.peek_op(close)
    }

    /// Skips to the end of a comprehension's clause.
    fn skip_clause(&mut self, close: &str) {
        let mut depth = 0usize;
        while let Some(token) = self.peek() {
            if depth == 0 && self.at_clause_end(close) {
                return;
            }
            if token.kind == Kind::Op {
                match token.text.as_str() {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" if depth == 0 => return,
                    ")" | "]" | "}" => depth -= 1,
                    _ => {}
                }
            }
            self.position += 1;
        }
    }

    /// A clause's value through the clause's end: one expression, else its source text.
    fn clause_part(&mut self, close: &str) -> Expr {
        let from = self.position;
        if let Ok(value) = self.unary()
            && self.at_clause_end(close)
        {
            return value;
        }
        self.position = from;
        self.skip_clause(close);
        Expr::Opaque(self.text(from))
    }

    /// An `if` clause's condition: a comparison of two expressions, else its source text.
    fn condition(&mut self, close: &str) -> Condition {
        let from = self.position;
        if let Ok(left) = self.unary() {
            let comparison = if self.peek_op("==") {
                Some((Comparison::Equal, 1))
            } else if self.peek_op("!=") {
                Some((Comparison::NotEqual, 1))
            } else if self.peek_name("in") {
                Some((Comparison::In, 1))
            } else if self.peek_name("not")
                && self
                    .tokens
                    .get(self.position + 1)
                    .is_some_and(|t| t.kind == Kind::Name && t.text == "in")
            {
                Some((Comparison::NotIn, 2))
            } else {
                None
            };
            if let Some((comparison, width)) = comparison {
                self.position += width;
                if let Ok(right) = self.unary()
                    && self.at_clause_end(close)
                {
                    return Condition::Compare(left, comparison, right);
                }
            }
        }
        self.position = from;
        self.skip_clause(close);
        Condition::Opaque(self.text(from))
    }
}
