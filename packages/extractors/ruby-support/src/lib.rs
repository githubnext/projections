//! Reads the declarative Ruby that Rails and other Ruby tools keep their
//! configuration in (`config/routes.rb`) without running Ruby, and runs the
//! Ruby built-ins' programs.
//!
//! [`parse`] turns source into statements: calls with their arguments and
//! blocks, literals, constants, lambdas and conditionals. What it doesn't
//! model, it keeps as text ([`Kind::Other`], [`Stmt::Other`]), so a reader
//! can report what it didn't evaluate instead of guessing.
//!
//! [`program::run`] runs a Ruby built-in's program (`rails-schema`'s and
//! `rails-routes`'), with the machine's Ruby, isolated: interim, until the Ruby
//! extractors publish to RubyGems
//! (`.decisions/0102-built-ins-bundled-until-their-package-publishes.md`).
#![cfg_attr(
    test,
    allow(
        clippy::disallowed_methods,
        reason = "tests start their fixtures' programs directly; extractors start theirs through Context::tool"
    )
)]

mod ast;
pub mod inflect;
mod lex;
mod parse;
pub mod program;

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
