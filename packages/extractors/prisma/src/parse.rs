//! A parser for the Prisma Schema Language (PSL).
//!
//! It produces a syntax tree of top-level blocks. It accepts the grammar Prisma's
//! own parser accepts for `datasource`, `generator`, `model`, `view`, `type` and
//! `enum` blocks, and rejects anything else with a file and line, never skipping
//! input it doesn't understand.

mod ast;
mod expr;
mod lex;
mod parser;

pub use ast::*;

use anyhow::Result;
use parser::Parser;
use std::collections::BTreeMap;

/// The failure of a schema file `path` that doesn't parse at `line`, for `message`.
fn unparsed(path: &str, line: usize, message: impl std::fmt::Display) -> anyhow::Error {
    projections_extractor_sdk::fail(
        "A Prisma schema file doesn't parse: fix the syntax the first error names",
        Some(projections_extractor_sdk::Diagnostic::new(message.to_string()).at(path, Some(line as u64))),
    )
}

/// Parses one schema file. `file` indexes the file in the multi-file schema.
pub fn parse(source: &str, path: &str, file: usize) -> Result<Vec<Block>> {
    let (tokens, docs) = lex::lex(source, path)?;
    let mut blocks = Parser {
        tokens,
        position: 0,
        file,
        path,
    }
    .schema()?;
    let docs: BTreeMap<usize, String> = docs.into_iter().collect();
    for block in &mut blocks {
        block.docs = above(&docs, block.span.line);
        for field in &mut block.fields {
            field.docs = above(&docs, field.span.line);
        }
        for value in &mut block.values {
            value.docs = above(&docs, value.span.line);
        }
    }
    Ok(blocks)
}

/// The documentation comments on the lines just above `line`, in order: the run that ends on the line before it.
fn above(docs: &BTreeMap<usize, String>, line: usize) -> Vec<String> {
    let mut run = Vec::new();
    let mut at = line;
    while let Some(text) = at.checked_sub(1).and_then(|before| docs.get(&before)) {
        run.push(text.clone());
        at -= 1;
    }
    run.reverse();
    run
}

#[cfg(test)]
mod tests;
