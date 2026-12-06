//! A Java class body's fields, methods and constructors.

use super::super::Parser;
use crate::syntax::{Annotation, Expr, Field, TypeDecl};
use anyhow::{Result, bail};

impl Parser<'_> {
    /// A field declaration, or a method or constructor, which is skipped.
    pub(super) fn java_member(
        &mut self,
        decl: &mut TypeDecl,
        annotations: Vec<Annotation>,
        modifiers: Vec<String>,
        line: usize,
    ) -> Result<()> {
        if self.at('<') {
            self.skip_angles()?;
        }
        let ty = self.type_ref()?;
        // A constructor's name is its type; a method's follows its return type.
        if self.at('(') || (self.ident().is_some() && self.at_offset(1, '(')) {
            if !self.at('(') {
                self.bump();
            }
            return self.skip_method();
        }
        loop {
            let name = self.expect_ident()?;
            let mut ty = ty.clone();
            while self.at('[') && self.at_offset(1, ']') {
                self.i += 2;
                ty.array += 1;
            }
            let value = if self.eat('=') { self.initializer()? } else { None };
            decl.fields.push(Field {
                name,
                ty: Some(ty),
                annotations: annotations.clone(),
                modifiers: modifiers.clone(),
                value,
                parameter: false,
                line,
            });
            if self.eat(';') {
                return Ok(());
            }
            if !self.eat(',') {
                bail!(self.error("expected `,` or `;` after a field"));
            }
        }
    }

    /// A method's parameters, `throws` clause, default value and body.
    fn skip_method(&mut self) -> Result<()> {
        self.skip_group()?;
        loop {
            if self.at_end() {
                bail!(self.error("unclosed method"));
            }
            if self.eat(';') {
                return Ok(());
            }
            if self.at('{') {
                return self.skip_group();
            }
            if self.at('(') || self.at('[') {
                self.skip_group()?;
            } else {
                self.bump();
            }
        }
    }

    /// A field's initializer up to the `,` or `;` that ends it: its value when it is
    /// a constant expression, and otherwise none.
    fn initializer(&mut self) -> Result<Option<Expr>> {
        let start = self.i;
        if let Ok(value) = self.expr()
            && (self.at(',') || self.at(';'))
        {
            return Ok(Some(value));
        }
        self.i = start;
        while !(self.at(',') || self.at(';')) {
            if self.at_end() {
                bail!(self.error("unclosed field initializer"));
            }
            if self.at_word("new") {
                // `new HashMap<String, Long>()`: the type's commas don't end the field.
                self.bump();
                self.type_ref()?;
            } else if self.at('(') || self.at('[') || self.at('{') {
                self.skip_group()?;
            } else if !self.skip_type_arguments()? {
                self.bump();
            }
        }
        Ok(None)
    }
}
