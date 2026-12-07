//! Annotation argument values, evaluated through the source index. An argument
//! this reader can't evaluate, such as a constant the scanned sources don't
//! declare, is recorded in `metadata.unresolved` and reads as no value, so the
//! mapping falls back to JPA's default rather than to a wrong value.

use super::Mapper;
use crate::index::{At, Constant};
use crate::jpa;
use crate::syntax::{Annotation, Expr};

impl<'a> Mapper<'a> {
    /// The value of an annotation's argument `name` written at `at`.
    fn evaluate(&mut self, at: &At<'a>, annotation: Option<&Annotation>, name: &str) -> Option<Constant> {
        let annotation = annotation?;
        let expr = jpa::arg(annotation, name)?;
        let value = self.index.value(at, expr);
        if value.is_none() && matches!(expr, Expr::Path(_) | Expr::Concat(_) | Expr::Num(_) | Expr::Template(_)) {
            let path = &self.index.sources[at.file].path;
            let line = annotation.line;
            self.unresolved(format!(
                "{path}:{line}: the value of {name} isn't a constant this reader evaluates from the scanned sources"
            ));
        }
        value
    }

    /// A string argument; an empty one, JPA's default, reads as none.
    pub(super) fn text(&mut self, at: &At<'a>, annotation: Option<&Annotation>, name: &str) -> Option<String> {
        match self.evaluate(at, annotation, name)? {
            Constant::Str(text) if !text.is_empty() => Some(text),
            _ => None,
        }
    }

    pub(super) fn integer(&mut self, at: &At<'a>, annotation: Option<&Annotation>, name: &str) -> Option<i64> {
        match self.evaluate(at, annotation, name)? {
            Constant::Int(value, _) => Some(value),
            _ => None,
        }
    }

    pub(super) fn flag(&mut self, at: &At<'a>, annotation: Option<&Annotation>, name: &str) -> Option<bool> {
        match self.evaluate(at, annotation, name)? {
            Constant::Bool(value) => Some(value),
            _ => None,
        }
    }
}
