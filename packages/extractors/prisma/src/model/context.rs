//! Resolution context: schema file paths for errors, and declared type names.

use crate::parse::Span;
use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail};

pub(super) const SCALARS: [&str; 9] = [
    "String", "Boolean", "Int", "BigInt", "Float", "Decimal", "DateTime", "Json", "Bytes",
];

pub(super) struct Context<'a> {
    pub(super) paths: Vec<&'a str>,
}

impl Context<'_> {
    pub(super) fn fail<T>(&self, span: Span, message: impl std::fmt::Display) -> Result<T> {
        Err(fail(
            "The Prisma schema isn't valid: fix the declaration the first error names",
            Some(self.at(span, message)),
        ))
    }

    /// The failure of a schema that uses what this extractor doesn't read yet, `message` its first error at `span`: a
    /// snapshot of the schema reads instead.
    pub(super) fn unsupported<T>(&self, span: Span, message: impl std::fmt::Display) -> Result<T> {
        Err(fail(
            "The Prisma schema uses something this extractor doesn't read yet: set inputs.snapshot to a pre-exported schema",
            Some(self.at(span, message)),
        ))
    }

    /// `message` as the first error, at `span`.
    pub(super) fn at(&self, span: Span, message: impl std::fmt::Display) -> Diagnostic {
        Diagnostic::new(message.to_string()).at(self.paths[span.file], Some(span.line as u64))
    }
}

/// What a type name declared in the schema refers to.
pub(super) enum Declared {
    Model(usize),
    Enum(usize),
    Composite,
}
