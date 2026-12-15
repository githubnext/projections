//! A record's components and an enum's constants.

use super::super::Parser;
use crate::syntax::{Field, TypeDecl};
use anyhow::{Result, bail};

impl Parser<'_> {
    /// A record's components, which are its fields.
    pub(super) fn components(&mut self, decl: &mut TypeDecl) -> Result<()> {
        self.expect('(')?;
        while !self.eat(')') {
            let line = self.line();
            let (annotations, modifiers) = self.java_prefix()?;
            let ty = self.type_ref()?;
            let name = self.expect_ident()?;
            decl.fields.push(Field {
                name,
                ty: Some(ty),
                annotations,
                modifiers,
                value: None,
                parameter: true,
                line,
            });
            if !self.eat(',') && !self.at(')') {
                bail!(self.error("expected `,` or `)`"));
            }
        }
        Ok(())
    }

    /// An enum's constants, up to the `;` that ends them or the body's `}`.
    pub(super) fn java_constants(&mut self, decl: &mut TypeDecl) -> Result<()> {
        loop {
            self.annotation_run()?;
            if self.eat(';') || self.at('}') {
                return Ok(());
            }
            decl.constants.push(self.expect_ident()?);
            if self.at('(') {
                self.skip_group()?;
            }
            if self.at('{') {
                self.skip_group()?;
            }
            if !self.eat(',') && !self.at(';') && !self.at('}') {
                bail!(self.error("expected `,`, `;` or `}` after an enum constant"));
            }
        }
    }
}
