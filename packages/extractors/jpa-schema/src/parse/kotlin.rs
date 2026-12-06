//! Kotlin declarations: classes, interfaces, objects and enum classes, with
//! their properties and primary constructors. Functions, initializers and
//! other statements are skipped.

mod members;

use super::Parser;
use crate::syntax::{Annotation, Field, Kind, TypeDecl};
use anyhow::{Result, bail};

const MODIFIERS: [&str; 29] = [
    "public",
    "protected",
    "private",
    "internal",
    "open",
    "final",
    "abstract",
    "sealed",
    "override",
    "lateinit",
    "const",
    "data",
    "enum",
    "annotation",
    "companion",
    "inner",
    "value",
    "inline",
    "external",
    "expect",
    "actual",
    "tailrec",
    "operator",
    "infix",
    "suspend",
    "vararg",
    "noinline",
    "crossinline",
    "fun",
];

/// Annotations and modifiers waiting for the declaration they belong to.
#[derive(Default)]
struct Pending {
    annotations: Vec<Annotation>,
    modifiers: Vec<String>,
}

impl Pending {
    fn take(&mut self) -> (Vec<Annotation>, Vec<String>) {
        (std::mem::take(&mut self.annotations), std::mem::take(&mut self.modifiers))
    }

    fn clear(&mut self) {
        self.annotations.clear();
        self.modifiers.clear();
    }
}

/// What a Kotlin scope (a file or a class body) declares.
#[derive(Default)]
struct Scope {
    types: Vec<TypeDecl>,
    properties: Vec<Field>,
}

impl Parser<'_> {
    /// Whether the current word is a modifier: a soft keyword followed by another word or an annotation.
    fn kotlin_modifier(&self) -> bool {
        let next_word = self.ident_at(1).is_some() || self.at_offset(1, '@');
        self.ident().is_some_and(|word| MODIFIERS.contains(&word)) && next_word && !self.t[self.i + 1].newline
    }

    fn kotlin_kind(&self, modifiers: &[String]) -> Option<Kind> {
        let has = |modifier: &str| modifiers.iter().any(|m| m == modifier);
        match self.ident()? {
            "class" if has("enum") => Some(Kind::Enum),
            "class" if has("annotation") => Some(Kind::AnnotationType),
            "class" => Some(Kind::Class),
            "interface" => Some(Kind::Interface),
            "object" => Some(Kind::Object),
            _ => None,
        }
    }

    /// Whether a type keyword declares a type: an `object` without a name is an
    /// object expression unless it is a companion.
    fn declares(&self, kind: Kind, modifiers: &[String]) -> bool {
        kind != Kind::Object || self.ident_at(1).is_some_and(|word| word != "constructor") || modifiers.iter().any(|m| m == "companion")
    }

    /// One step of a scope: a declaration, or a token skipped.
    fn kotlin_step(&mut self, scope: &mut Scope, pending: &mut Pending) -> Result<()> {
        if self.at('@') {
            pending.annotations.extend(self.annotations()?);
        } else if self.kotlin_modifier() {
            pending.modifiers.push(self.expect_ident()?);
        } else if self.at_word("val") || self.at_word("var") {
            let (annotations, modifiers) = pending.take();
            scope.properties.extend(self.property(annotations, modifiers)?);
        } else if let Some(kind) = self.kotlin_kind(&pending.modifiers)
            && self.declares(kind, &pending.modifiers)
        {
            let (annotations, modifiers) = pending.take();
            scope.types.push(self.kotlin_type(kind, annotations, modifiers)?);
        } else if self.at('(') || self.at('[') || self.at('{') {
            pending.clear();
            self.skip_group()?;
        } else {
            pending.clear();
            self.bump();
        }
        Ok(())
    }

    pub(super) fn kotlin_top(&mut self) -> Result<(Vec<TypeDecl>, Vec<Field>)> {
        let (mut scope, mut pending) = (Scope::default(), Pending::default());
        while !self.at_end() {
            self.kotlin_step(&mut scope, &mut pending)?;
        }
        Ok((scope.types, scope.properties))
    }

    /// A class body's members up to its closing `}`.
    fn kotlin_body(&mut self, decl: &mut TypeDecl) -> Result<()> {
        if decl.kind == Kind::Enum {
            self.entries(decl)?;
        }
        let (mut scope, mut pending) = (Scope::default(), Pending::default());
        while !self.eat('}') {
            if self.at_end() {
                bail!(self.error(format!("unclosed declaration of {}", decl.name)));
            }
            self.kotlin_step(&mut scope, &mut pending)?;
        }
        decl.fields.extend(scope.properties);
        decl.nested.extend(scope.types);
        Ok(())
    }

    /// The supertypes after `:`, marking those the class constructs (`Base()`).
    fn kotlin_supertypes(&mut self, decl: &mut TypeDecl) -> Result<()> {
        loop {
            let ty = self.type_ref()?;
            let constructed = self.at('(') && !self.at_newline();
            if constructed {
                self.skip_group()?;
            }
            if self.at_word("by") {
                // Delegation to an object or a constructed one.
                self.bump();
                self.dotted()?;
                if self.at('(') {
                    self.skip_group()?;
                }
            }
            decl.supertypes.push((ty, constructed));
            if !self.eat(',') {
                return Ok(());
            }
        }
    }

    fn kotlin_type(&mut self, kind: Kind, annotations: Vec<Annotation>, modifiers: Vec<String>) -> Result<TypeDecl> {
        let line = self.line();
        self.bump();
        let anonymous = kind == Kind::Object && (self.ident().is_none() || self.at_word("constructor"));
        let name = if anonymous { "Companion".to_owned() } else { self.expect_ident()? };
        let mut decl = TypeDecl::new(kind, name, line);
        decl.annotations = annotations;
        decl.modifiers = modifiers;
        if self.at('<') {
            self.skip_angles()?;
        }
        self.primary_constructor(&mut decl)?;
        if self.eat(':') {
            self.kotlin_supertypes(&mut decl)?;
        }
        if self.at_word("where") {
            self.bump();
            while !self.at('{') && !self.at_end() && !self.at_newline() {
                self.bump();
            }
        }
        if self.eat('{') {
            self.kotlin_body(&mut decl)?;
        }
        Ok(decl)
    }
}
