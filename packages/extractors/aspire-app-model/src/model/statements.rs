//! Statements in order: declarations, assignments and expressions, under the conditions and loops that enclose them.

use super::{CONDITIONS, Evaluator, Value};
use crate::lexer::Token;
use crate::parse::{self, Item};

impl Evaluator<'_, '_> {
    /// Reads statements in order; a `return` ends them with its value.
    pub(super) fn items(&mut self, items: &[Item]) -> Option<Value> {
        for item in items {
            match item {
                Item::Statement(tokens) => {
                    if parse::method(tokens, None).is_some() {
                        continue;
                    }
                    if let Some(value) = self.statement(tokens) {
                        return Some(value);
                    }
                }
                Item::Block { head, body } => {
                    if let Some(method) = parse::method(head, Some(body)) {
                        // An entry point runs; any other method runs only when called.
                        if method.name == "Main" && self.frames.is_empty() {
                            self.items(body);
                        }
                        continue;
                    }
                    let conditional = head.first().is_some_and(|t| CONDITIONS.iter().any(|word| t.keyword(word)))
                        || head.iter().any(|t| t.keyword("case") || t.keyword("default"));
                    // `x = y switch {`, a `using (var x = …)` block and the like read their head too.
                    if head.first().is_some_and(|t| t.keyword("using")) {
                        self.statement(head);
                    }
                    self.conditional += usize::from(conditional);
                    let returned = self.items(body);
                    self.conditional -= usize::from(conditional);
                    if returned.is_some() && !self.frames.is_empty() {
                        return returned;
                    }
                }
            }
        }
        None
    }

    pub(super) fn statement(&mut self, tokens: &[Token]) -> Option<Value> {
        let mut tokens = tokens;
        let mut conditional = false;
        loop {
            let first = tokens.first()?;
            if ["if", "while", "for", "foreach", "using", "lock", "fixed"]
                .iter()
                .any(|word| first.keyword(word))
                && tokens.get(1).is_some_and(|t| t.is("("))
            {
                let close = parse::closing(tokens, 1)?;
                conditional |= !first.keyword("using") && !first.keyword("lock") && !first.keyword("fixed");
                tokens = &tokens[close + 1..];
            } else if first.keyword("else") {
                conditional = true;
                tokens = &tokens[1..];
            } else if [
                "using",
                "do",
                "try",
                "finally",
                "unsafe",
                "const",
                "static",
                "readonly",
                "private",
                "public",
                "internal",
                "protected",
            ]
            .iter()
            .any(|word| first.keyword(word))
            {
                tokens = &tokens[1..];
            } else {
                break;
            }
        }
        self.conditional += usize::from(conditional);
        let result = self.simple_statement(tokens);
        self.conditional -= usize::from(conditional);
        result
    }

    pub(super) fn simple_statement(&mut self, tokens: &[Token]) -> Option<Value> {
        let first = tokens.first()?;
        if first.keyword("return") {
            return Some(self.eval(&parse::expression(&tokens[1..])));
        }
        if ["yield", "throw", "break", "continue", "goto", "case", "default"]
            .iter()
            .any(|word| first.keyword(word))
        {
            return None;
        }
        match parse::find(tokens, "=") {
            Some(equals) => {
                let value = self.eval(&parse::expression(&tokens[equals + 1..]));
                let target = &tokens[..equals];
                let name = target.last().and_then(Token::ident);
                let member = target.len() > 1 && (target[target.len() - 2].is(".") || target[target.len() - 2].is("?."));
                if let Some(name) = name
                    && !member
                {
                    self.bind(name, value);
                }
            }
            None => {
                self.eval(&parse::expression(tokens));
            }
        }
        None
    }

    pub(super) fn bind(&mut self, name: &str, value: Value) {
        match self.frames.last_mut() {
            Some(frame) => frame.insert(name.to_owned(), value),
            None => self.globals.insert(name.to_owned(), value),
        };
    }

    pub(super) fn lookup(&self, name: &str) -> Value {
        self.frames
            .last()
            .and_then(|frame| frame.get(name))
            .or_else(|| self.globals.get(name))
            .cloned()
            .unwrap_or(Value::Unknown)
    }
}
