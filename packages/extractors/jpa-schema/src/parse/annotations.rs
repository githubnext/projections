//! Annotations and the constant expressions their arguments hold.

use super::Parser;
use crate::syntax::{Annotation, Arg, Expr};
use anyhow::{Result, bail};

impl Parser<'_> {
    /// The annotations at `@`: one, or Kotlin's `@field:[Id GeneratedValue]`.
    pub(super) fn annotations(&mut self) -> Result<Vec<Annotation>> {
        let line = self.line();
        self.expect('@')?;
        let target = if self.kotlin && self.ident().is_some() && self.at_offset(1, ':') && !self.at_offset(2, ':') {
            let target = self.ident().map(str::to_owned);
            self.i += 2;
            target
        } else {
            None
        };
        if self.kotlin && self.eat('[') {
            let mut list = Vec::new();
            while !self.eat(']') {
                if self.at_end() {
                    bail!(self.error("unclosed annotation list"));
                }
                list.push(self.annotation(target.clone(), line)?);
            }
            return Ok(list);
        }
        Ok(vec![self.annotation(target, line)?])
    }

    /// Any annotations here, each kept.
    pub(super) fn annotation_run(&mut self) -> Result<Vec<Annotation>> {
        let mut found = Vec::new();
        while self.at('@') && self.ident_at(1) != Some("interface") {
            found.extend(self.annotations()?);
        }
        Ok(found)
    }

    fn annotation(&mut self, target: Option<String>, line: usize) -> Result<Annotation> {
        let name = self.dotted()?.join(".");
        // Kotlin's arguments must start on the annotation's line; on the next, `(` begins something else.
        let args = if self.at('(') && !(self.kotlin && self.at_newline()) {
            self.args()?
        } else {
            Vec::new()
        };
        Ok(Annotation { name, target, args, line })
    }

    /// Arguments in parentheses: `(value)` or `(name = value, …)`.
    pub(super) fn args(&mut self) -> Result<Vec<Arg>> {
        self.expect('(')?;
        let mut args = Vec::new();
        while !self.eat(')') {
            let named = self.ident().is_some() && self.at_offset(1, '=') && !self.at_offset(2, '=');
            let name = if named {
                let name = self.ident().map(str::to_owned);
                self.i += 2;
                name
            } else {
                None
            };
            let value = self.argument()?;
            args.push(Arg { name, value });
            if !self.eat(',') && !self.at(')') {
                bail!(self.error("expected `,` or `)`"));
            }
        }
        Ok(args)
    }

    pub(super) fn at_terminator(&self) -> bool {
        self.at(',') || self.at(')') || self.at('}') || self.at(']')
    }

    /// One argument's value; one this parser doesn't read is skipped as `Other`.
    pub(super) fn argument(&mut self) -> Result<Expr> {
        let start = self.i;
        if let Ok(value) = self.expr()
            && self.at_terminator()
        {
            return Ok(value);
        }
        self.i = start;
        while !self.at_terminator() {
            if self.at_end() {
                bail!(self.error("unclosed arguments"));
            }
            if self.at('(') || self.at('[') || self.at('{') {
                self.skip_group()?;
            } else if !self.skip_type_arguments()? {
                self.bump();
            }
        }
        Ok(Expr::Other)
    }
}
