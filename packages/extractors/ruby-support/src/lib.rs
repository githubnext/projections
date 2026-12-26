//! Reads the declarative Ruby that Rails and other Ruby tools keep their
//! configuration in (`db/schema.rb`, `config/routes.rb`) without running Ruby.
//!
//! [`parse`] turns source into statements: calls with their arguments and
//! blocks, literals, constants, lambdas and conditionals. What it doesn't
//! model, it keeps as text ([`Kind::Other`], [`Stmt::Other`]), so a reader
//! can report what it didn't evaluate instead of guessing.

mod ast;
pub mod inflect;
mod lex;
mod parse;

pub use ast::{Arg, Block, Call, Expr, Kind, Stmt};
pub use parse::parse;

/// Where Ruby source doesn't parse, and why: what [`parse`] fails with, read as `path:line: message`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyntaxError {
    /// The path [`parse`] was given.
    pub path: String,
    pub line: usize,
    pub message: String,
}

impl SyntaxError {
    pub(crate) fn at(path: &str, line: usize, message: impl Into<String>) -> anyhow::Error {
        SyntaxError {
            path: path.to_owned(),
            line,
            message: message.into(),
        }
        .into()
    }
}

impl std::fmt::Display for SyntaxError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}:{}: {}", self.path, self.line, self.message)
    }
}

impl std::error::Error for SyntaxError {}
