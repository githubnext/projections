//! Kotlin properties, primary constructor parameters and enum entries.

use super::super::Parser;
use crate::syntax::{Annotation, Expr, Field, Kind, TypeDecl, TypeRef};
use anyhow::{Result, bail};

/// A number literal's type, `-` included: `0L` is a `Long`, `1.5f` a `Float`,
/// and `-0x1F` an `Int` (Kotlin has no hexadecimal floating-point literals).
fn number_type(text: &str) -> &'static str {
    let text = text.strip_prefix('-').unwrap_or(text);
    let hex = text.starts_with("0x") || text.starts_with("0X");
    if text.ends_with(['L', 'l']) {
        "Long"
    } else if !hex && text.ends_with(['f', 'F']) {
        "Float"
    } else if !hex && (text.contains('.') || text.contains(['e', 'E'])) {
        "Double"
    } else {
        "Int"
    }
}

/// The type Kotlin infers for a literal initializer: a sum is a `String` when a
/// string takes part, and otherwise the widest of its numbers.
fn literal_type(value: &Expr) -> Option<&'static str> {
    match value {
        Expr::Str(_) | Expr::Template(_) => Some("String"),
        Expr::Bool(_) => Some("Boolean"),
        Expr::Num(text) => Some(number_type(text)),
        Expr::Concat(parts) => {
            let types = parts.iter().map(literal_type).collect::<Option<Vec<_>>>()?;
            ["String", "Double", "Float", "Long", "Int"]
                .into_iter()
                .find(|ty| types.contains(ty))
        }
        _ => None,
    }
}

fn inferred(value: &Expr) -> Option<TypeRef> {
    Some(TypeRef {
        path: vec![literal_type(value)?.to_owned()],
        args: Vec::new(),
        array: 0,
        nullable: false,
    })
}

impl Parser<'_> {
    /// A property's initializer: its value when it is a constant expression ending the statement.
    fn kotlin_value(&mut self) -> Option<Expr> {
        let start = self.i;
        match self.expr() {
            Ok(value) if self.at_end() || self.at_newline() || self.at(';') || self.at('}') => Some(value),
            _ => {
                self.i = start;
                None
            }
        }
    }

    /// A `val` or `var` at the current token, if it has a backing field: not an
    /// extension property, a delegated one, or one with a getter and no initializer.
    pub(super) fn property(&mut self, annotations: Vec<Annotation>, modifiers: Vec<String>) -> Result<Option<Field>> {
        let line = self.line();
        self.bump();
        if self.at('<') {
            self.skip_angles()?;
        }
        if self.at('(') {
            // Destructuring declares local values, not properties.
            return Ok(None);
        }
        let path = self.dotted()?;
        let ty = if self.eat(':') { Some(self.type_ref()?) } else { None };
        let (initialized, value) = if self.eat('=') {
            (true, self.kotlin_value())
        } else {
            (false, None)
        };
        let computed = !initialized && (self.at_word("get") || modifiers.iter().any(|m| m == "abstract"));
        if path.len() > 1 || self.at_word("by") || computed {
            return Ok(None);
        }
        let ty = ty.or_else(|| value.as_ref().and_then(inferred));
        Ok(Some(Field {
            name: path.into_iter().next().unwrap_or_default(),
            ty,
            annotations,
            modifiers,
            value,
            parameter: false,
            line,
        }))
    }

    /// The annotations and modifiers before a constructor parameter.
    fn parameter_prefix(&mut self) -> Result<(Vec<Annotation>, Vec<String>)> {
        let (mut annotations, mut modifiers) = (Vec::new(), Vec::new());
        loop {
            if self.at('@') {
                annotations.extend(self.annotations()?);
            } else if self.kotlin_modifier() {
                modifiers.push(self.expect_ident()?);
            } else {
                return Ok((annotations, modifiers));
            }
        }
    }

    /// A default value, up to the `,` or `)` that ends it.
    fn skip_default(&mut self) -> Result<()> {
        while !self.at(',') && !self.at(')') {
            if self.at_end() {
                bail!(self.error("unclosed constructor"));
            }
            if self.at('(') || self.at('[') || self.at('{') {
                self.skip_group()?;
            } else if !self.skip_type_arguments()? {
                self.bump();
            }
        }
        Ok(())
    }

    /// The primary constructor, if there is one: its `val` and `var` parameters are properties.
    pub(super) fn primary_constructor(&mut self, decl: &mut TypeDecl) -> Result<()> {
        let start = self.i;
        self.parameter_prefix()?;
        if !self.eat_word("constructor") && !self.at('(') {
            self.i = start;
            return Ok(());
        }
        if !self.eat('(') {
            bail!(self.error("expected the constructor's parameters"));
        }
        while !self.eat(')') {
            let line = self.line();
            let (annotations, modifiers) = self.parameter_prefix()?;
            let property = self.at_word("val") || self.at_word("var");
            if property {
                self.bump();
            }
            let name = self.expect_ident()?;
            self.expect(':')?;
            let ty = self.type_ref()?;
            if self.eat('=') {
                self.skip_default()?;
            }
            if property {
                decl.fields.push(Field {
                    name,
                    ty: Some(ty),
                    annotations,
                    modifiers,
                    value: None,
                    parameter: true,
                    line,
                });
            }
            if !self.eat(',') && !self.at(')') {
                bail!(self.error("expected `,` or `)`"));
            }
        }
        Ok(())
    }

    fn eat_word(&mut self, word: &str) -> bool {
        let found = self.at_word(word);
        if found {
            self.bump();
        }
        found
    }

    /// An enum class's entries, up to the `;` that ends them or the body's `}`.
    pub(super) fn entries(&mut self, decl: &mut TypeDecl) -> Result<()> {
        debug_assert_eq!(decl.kind, Kind::Enum);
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
                bail!(self.error("expected `,`, `;` or `}` after an enum entry"));
            }
        }
    }
}
