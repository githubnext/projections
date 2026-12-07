//! Reads Elixir source (a Phoenix router, Ecto schema modules and migrations)
//! without running Elixir, Mix or the compiler.
//!
//! [`parse`] turns source into expressions: calls with their arguments and
//! `do`/`end` blocks, keyword lists, literals, aliases, module attributes and
//! operators. It doesn't expand macros or evaluate anything; each expression
//! keeps its line and source text, so a reader can quote what it didn't
//! interpret rather than guess.

mod ast;
mod lex;
mod parse;

pub use ast::{Arg, Block, Call, Expr, Kind, keyword};
pub use parse::parse;
