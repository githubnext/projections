//! Statements in order: declarations, assignments and expressions, under the conditions and loops that enclose them.

use super::{CONDITIONS, Evaluator, Value, merge};
use crate::lexer::Token;
use crate::parse::{self, Item};
use std::collections::HashMap;

impl Evaluator<'_, '_> {
    /// Reads statements in order; a `return` ends them with its value.
    pub(super) fn items(&mut self, items: &[Item]) -> Option<Value> {
        let mut groups: Vec<super::branches::Group> = Vec::new();
        for item in items {
            let first = match item {
                Item::Statement(tokens) => tokens.first(),
                Item::Block { head, .. } => head.first(),
            };
            self.branch(&mut groups, first.map_or(0, |token| token.line));
            match item {
                Item::Statement(tokens) => {
                    if parse::method(tokens, None).is_some() || parse::property(tokens).is_some() {
                        continue;
                    }
                    self.line = tokens.first().map_or(self.line, |token| token.line);
                    let entered = self.enter(tokens.first().map_or(0, |token| token.line));
                    let returned = self.statement(tokens);
                    self.leave(entered);
                    if let Some(value) = returned {
                        return Some(value);
                    }
                }
                Item::Block { head, body } => {
                    self.line = head.first().map_or(self.line, |token| token.line);
                    let entered = self.enter(head.first().map_or(0, |token| token.line));
                    let returned = self.block(head, body);
                    self.leave(entered);
                    if returned.is_some() {
                        return returned;
                    }
                }
            }
        }
        self.branch(&mut groups, usize::MAX);
        None
    }

    /// Enters the conditional compilation branches enclosing `line` of the file being read that the known symbols
    /// don't decide, beyond those already entered: what is read there is conditional. How many it entered, for
    /// [`Self::leave`].
    pub(super) fn enter(&mut self, line: usize) -> usize {
        let Some(conditions) = self.conditions.get(self.file) else {
            return 0;
        };
        let new: Vec<String> = conditions
            .at(line)
            .iter()
            .filter(|clause| !self.directives.contains(clause))
            .cloned()
            .collect();
        self.directives.extend(new.iter().cloned());
        self.conditional += usize::from(!new.is_empty());
        self.compiled += usize::from(!new.is_empty());
        new.len()
    }

    pub(super) fn leave(&mut self, entered: usize) {
        if entered > 0 {
            self.directives.truncate(self.directives.len() - entered);
            self.conditional -= 1;
            self.compiled -= 1;
        }
    }

    /// Reads a block: a method's declaration (an entry point runs), or a statement with a body, whose `return` ends
    /// the helper being followed.
    fn block(&mut self, head: &[Token], body: &[Item]) -> Option<Value> {
        if let Some(method) = parse::method(head, Some(body)) {
            // An entry point runs; any other method runs only when called.
            if method.name == "Main" && self.frames.is_empty() {
                self.items(body);
            }
            return None;
        }
        let conditional = head.first().is_some_and(|t| CONDITIONS.iter().any(|word| t.keyword(word)))
            || head.iter().any(|t| t.keyword("case") || t.keyword("default"));
        self.condition(head);
        // `x = y switch {`, a `using (var x = …)` block and the like read their head too.
        if head.first().is_some_and(|t| t.keyword("using")) {
            self.statement(head);
        }
        let scoped = head
            .first()
            .is_some_and(|t| t.keyword("foreach"))
            .then(|| self.foreach(head))
            .flatten();
        self.conditional += usize::from(conditional);
        let returned = self.items(body);
        self.conditional -= usize::from(conditional);
        if let Some((name, previous)) = scoped {
            self.restore(&name, previous);
        }
        returned.filter(|_| !self.frames.is_empty())
    }

    pub(super) fn statement(&mut self, tokens: &[Token]) -> Option<Value> {
        let mut tokens = tokens;
        let mut conditional = false;
        let mut constant = false;
        // The variables of the `foreach` loops this statement is the body of, and what each name held before.
        let mut scoped = Vec::new();
        loop {
            let first = tokens.first()?;
            if ["if", "while", "for", "foreach", "using", "lock", "fixed"]
                .iter()
                .any(|word| first.keyword(word))
                && tokens.get(1).is_some_and(|t| t.is("("))
            {
                let close = parse::closing(tokens, 1)?;
                if first.keyword("foreach") {
                    scoped.extend(self.foreach(tokens));
                } else {
                    self.condition(tokens);
                }
                conditional |= !first.keyword("using") && !first.keyword("lock") && !first.keyword("fixed");
                tokens = &tokens[close + 1..];
            } else if first.keyword("else") {
                conditional = true;
                tokens = &tokens[1..];
            } else if first.keyword("case") || (first.keyword("default") && tokens.get(1).is_some_and(|t| t.is(":"))) {
                // A switch section's label, before its first statement.
                conditional = true;
                tokens = &tokens[parse::find(tokens, ":")? + 1..];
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
                constant |= first.keyword("const");
                tokens = &tokens[1..];
            } else {
                break;
            }
        }
        self.conditional += usize::from(conditional);
        let result = if constant {
            // `const string A = "a", B = A + "b";` declares each in turn.
            for declarator in parse::split(tokens, ",") {
                self.simple_statement(declarator);
            }
            None
        } else {
            self.simple_statement(tokens)
        };
        self.conditional -= usize::from(conditional);
        for (name, previous) in scoped.into_iter().rev() {
            self.restore(&name, previous);
        }
        result
    }

    pub(super) fn simple_statement(&mut self, tokens: &[Token]) -> Option<Value> {
        let first = tokens.first()?;
        if first.keyword("return") {
            let value = self.eval(&parse::expression(&tokens[1..]));
            let conditional = self.conditional;
            if let Some(frame) = self.frames.last_mut()
                && conditional > frame.entry
            {
                // One path returns here; the rest of the helper is another, which runs only when this one doesn't.
                frame.returns.push(value);
                frame.diverged += 1;
                self.conditional += 1;
                return None;
            }
            return Some(value);
        }
        if ["yield", "throw", "break", "continue", "goto"]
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

    /// Reads the condition of an `if`, `else if`, `while` or `switch` head (`if (…)`), for what it calls.
    fn condition(&mut self, head: &[Token]) {
        let at = usize::from(head.first().is_some_and(|t| t.keyword("else")));
        let keyword = head.get(at).is_some_and(|t| ["if", "while", "switch"].iter().any(|word| t.keyword(word)));
        if keyword
            && head.get(at + 1).is_some_and(|t| t.is("("))
            && let Some(close) = parse::closing(head, at + 1)
        {
            self.eval(&parse::expression(&head[at + 2..close]));
        }
    }

    /// Binds a `foreach` loop's variable (`foreach (var database in databases)`) to each element it iterates, for its
    /// body only: the name and what it held before, which [`Self::restore`] puts back after the body.
    fn foreach(&mut self, head: &[Token]) -> Option<(String, Option<Value>)> {
        let close = parse::closing(head, 1)?;
        let inner = &head[2..close];
        let at = inner.iter().position(|t| t.keyword("in"))?;
        let collection = self.eval(&parse::expression(&inner[at + 1..]));
        // A deconstruction (`var (name, value)`) binds nothing it can follow.
        let name = inner[..at].last().and_then(Token::ident)?.to_owned();
        let previous = self.locals().insert(name.clone(), super::objects::elements(collection));
        Some((name, previous))
    }

    /// Puts back what `name` held before a loop bound it, or unbinds it.
    fn restore(&mut self, name: &str, previous: Option<Value>) {
        let locals = self.locals();
        match previous {
            Some(value) => locals.insert(name.to_owned(), value),
            None => locals.remove(name),
        };
    }

    /// The variables of the helper being followed, else of the AppHost's file.
    pub(super) fn locals(&mut self) -> &mut HashMap<String, Value> {
        match self.frames.last_mut() {
            Some(frame) => &mut frame.locals,
            None => &mut self.globals,
        }
    }

    /// Binds `name`; under a condition, to what it held or this, since either path may run.
    pub(super) fn bind(&mut self, name: &str, value: Value) {
        // Only a runtime condition makes an assignment one alternative: a conditional compilation branch's is exact.
        let (entry, compiled) = self.frames.last().map_or((0, 0), |frame| (frame.entry, frame.compiled));
        let conditional = self.conditional - self.compiled > entry - compiled;
        let locals = match self.frames.last_mut() {
            Some(frame) => &mut frame.locals,
            None => &mut self.globals,
        };
        let value = match locals.get(name) {
            Some(existing) if conditional && *existing != value => merge(vec![existing.clone(), value]),
            _ => value,
        };
        locals.insert(name.to_owned(), value);
    }

    /// A name's value: a helper's local (or, in a local function, its declaring method's), else the file's; `None`
    /// when no statement read binds it.
    pub(super) fn find(&self, name: &str) -> Option<Value> {
        for frame in self.frames.iter().rev() {
            if let Some(value) = frame.locals.get(name) {
                return Some(value.clone());
            }
            if !frame.closure {
                break;
            }
        }
        // The AppHost file's own variables, which a helper in another file doesn't see.
        if self.file != self.main_file {
            return None;
        }
        self.globals.get(name).cloned()
    }
}
