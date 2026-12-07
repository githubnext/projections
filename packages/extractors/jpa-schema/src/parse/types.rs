//! Type references: Java's `Map<String, List<Pet>>` and `byte[]`, Kotlin's
//! `List<Pet>?` and function types.

use super::Parser;
use crate::syntax::TypeRef;
use anyhow::{Result, bail};

impl Parser<'_> {
    /// A Java or Kotlin type at the current token.
    pub(super) fn type_ref(&mut self) -> Result<TypeRef> {
        self.annotation_run()?;
        if self.kotlin && self.at_word("suspend") && !self.at_offset(1, '.') {
            self.bump();
        }
        if self.kotlin && self.at('(') {
            return self.function_type();
        }
        let path = self.dotted()?;
        let args = if self.at('<') { self.type_args()? } else { Vec::new() };
        let mut array = 0;
        loop {
            // Java allows annotations on array dimensions (`String @NonNull []`); others after a type begin the next declaration.
            let start = self.i;
            if !self.kotlin {
                self.annotation_run()?;
            }
            if self.at('[') && self.at_offset(1, ']') {
                self.i += 2;
            } else if !self.kotlin && self.at('.') && self.at_offset(1, '.') && self.at_offset(2, '.') {
                self.i += 3;
            } else {
                self.i = start;
                break;
            }
            array += 1;
        }
        let nullable = self.kotlin && self.eat('?');
        Ok(TypeRef {
            path,
            args,
            array,
            nullable,
        })
    }

    /// A Kotlin function type, `(Int) -> Unit`, or a parenthesized type.
    fn function_type(&mut self) -> Result<TypeRef> {
        self.skip_group()?;
        let path = if self.at('-') && self.at_offset(1, '>') {
            self.i += 2;
            self.type_ref()?;
            vec!["Function".to_owned()]
        } else {
            vec!["Any".to_owned()]
        };
        let nullable = self.eat('?');
        Ok(TypeRef {
            path,
            args: Vec::new(),
            array: 0,
            nullable,
        })
    }

    /// Type arguments in `<…>`: types, wildcards and variance.
    fn type_args(&mut self) -> Result<Vec<TypeRef>> {
        self.expect('<')?;
        let mut args = Vec::new();
        while !self.eat('>') {
            if self.at_end() {
                bail!(self.error("unclosed type arguments"));
            }
            if self.eat('?') || self.eat('*') {
                // A Java wildcard's bound is the argument it reads as; Kotlin's star is any.
                if self.at_word("extends") || self.at_word("super") {
                    self.bump();
                    args.push(self.type_ref()?);
                } else {
                    args.push(TypeRef {
                        path: vec!["?".to_owned()],
                        args: Vec::new(),
                        array: 0,
                        nullable: false,
                    });
                }
            } else {
                if self.kotlin && (self.at_word("in") || self.at_word("out")) && self.ident_at(1).is_some() {
                    self.bump();
                }
                args.push(self.type_ref()?);
            }
            if !self.eat(',') && !self.at('>') {
                bail!(self.error("expected `,` or `>`"));
            }
        }
        Ok(args)
    }
}
