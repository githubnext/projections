//! Java declarations: classes, interfaces, enums, records and annotation types,
//! with their fields. Methods, constructors and initializer blocks are skipped.

use super::Parser;
use crate::syntax::{Annotation, Field, Kind, TypeDecl};
use anyhow::{Result, bail};

const MODIFIERS: [&str; 13] = [
    "public",
    "protected",
    "private",
    "static",
    "final",
    "transient",
    "volatile",
    "abstract",
    "native",
    "synchronized",
    "strictfp",
    "default",
    "sealed",
];

type Prefix = (Vec<Annotation>, Vec<String>);

impl Parser<'_> {
    /// The annotations and modifiers before a declaration, in any order.
    fn java_prefix(&mut self) -> Result<Prefix> {
        let (mut annotations, mut modifiers) = (Vec::new(), Vec::new());
        loop {
            if self.at('@') && self.ident_at(1) != Some("interface") {
                annotations.extend(self.annotations()?);
            } else if let Some(word) = self.ident().filter(|word| MODIFIERS.contains(word)) {
                modifiers.push(word.to_owned());
                self.bump();
            } else if self.at_word("non") && self.at_offset(1, '-') && self.ident_at(2) == Some("sealed") {
                self.i += 3;
            } else {
                return Ok((annotations, modifiers));
            }
        }
    }

    /// The kind of type declared here, if one is.
    fn java_kind(&self) -> Option<Kind> {
        match self.ident() {
            Some("class") => Some(Kind::Class),
            Some("interface") => Some(Kind::Interface),
            Some("enum") => Some(Kind::Enum),
            // `record` is a name elsewhere; a record declaration names its components next.
            Some("record") if self.ident_at(1).is_some() && (self.at_offset(2, '(') || self.at_offset(2, '<')) => Some(Kind::Record),
            _ if self.at('@') && self.ident_at(1) == Some("interface") => Some(Kind::AnnotationType),
            _ => None,
        }
    }

    pub(super) fn java_top(&mut self) -> Result<Vec<TypeDecl>> {
        let mut types = Vec::new();
        while !self.at_end() {
            if self.eat(';') {
                continue;
            }
            let (annotations, modifiers) = self.java_prefix()?;
            match self.java_kind() {
                Some(kind) => types.push(self.java_type(kind, annotations, modifiers)?),
                // A module declaration, or what this parser doesn't read.
                None if self.at('{') => self.skip_group()?,
                None => self.bump(),
            }
        }
        Ok(types)
    }

    /// The types a header lists after `extends`, `implements` or `permits`.
    fn java_supertypes(&mut self, decl: &mut TypeDecl) -> Result<()> {
        while !self.at('{') {
            match self.ident() {
                Some("extends") => {
                    self.bump();
                    let superclass = decl.kind == Kind::Class;
                    loop {
                        let ty = self.type_ref()?;
                        decl.supertypes.push((ty, superclass));
                        if !self.eat(',') {
                            break;
                        }
                    }
                }
                Some(_) => {
                    self.bump();
                    self.type_ref()?;
                    while self.eat(',') {
                        self.type_ref()?;
                    }
                }
                None => bail!(self.error("expected `{` to open the declaration")),
            }
        }
        Ok(())
    }

    fn java_type(&mut self, kind: Kind, annotations: Vec<Annotation>, modifiers: Vec<String>) -> Result<TypeDecl> {
        let line = self.line();
        self.i += if kind == Kind::AnnotationType { 2 } else { 1 };
        let mut decl = TypeDecl::new(kind, self.expect_ident()?, line);
        decl.annotations = annotations;
        decl.modifiers = modifiers;
        if self.at('<') {
            self.skip_angles()?;
        }
        if kind == Kind::Record {
            self.components(&mut decl)?;
        }
        self.java_supertypes(&mut decl)?;
        self.expect('{')?;
        if kind == Kind::Enum {
            self.java_constants(&mut decl)?;
        }
        self.java_body(&mut decl)?;
        Ok(decl)
    }

    /// A record's components, which are its fields.
    fn components(&mut self, decl: &mut TypeDecl) -> Result<()> {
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
    fn java_constants(&mut self, decl: &mut TypeDecl) -> Result<()> {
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

    /// A class body's members up to its closing `}`.
    fn java_body(&mut self, decl: &mut TypeDecl) -> Result<()> {
        loop {
            if self.eat('}') {
                return Ok(());
            }
            if self.at_end() {
                bail!(self.error(format!("unclosed declaration of {}", decl.name)));
            }
            if self.eat(';') {
                continue;
            }
            let line = self.line();
            let (annotations, modifiers) = self.java_prefix()?;
            if let Some(kind) = self.java_kind() {
                let nested = self.java_type(kind, annotations, modifiers)?;
                decl.nested.push(nested);
            } else if self.at('{') {
                self.skip_group()?;
            } else {
                self.java_member(decl, annotations, modifiers, line)?;
            }
        }
    }
}

mod members;
