//! Reads lexed C# into what an AppHost is written in: blocks and statements,
//! method declarations (the helpers it calls), and fluent call chains.
//! Anything else is kept as its text, never rejected.

mod access;
mod brackets;
mod chain;
mod construct;
mod expr;
mod lambda;
mod method;

use crate::lexer::Token;
pub(crate) use access::member_access;
pub(crate) use brackets::{closing, find, parameters, split};
pub(crate) use expr::{Arg, Arm, Expr, LambdaBody, expression};
pub(crate) use method::{Body, Method, Parameter, extension_receiver, method, primary_constructor, property};

/// A statement, or a block with the tokens before its `{` (`if (x)`, a method's signature, `namespace N`).
#[derive(Clone, Debug)]
pub(crate) enum Item {
    Statement(Vec<Token>),
    Block { head: Vec<Token>, body: Vec<Item> },
}

/// The statements and blocks of a file.
pub(crate) fn items(tokens: &[Token]) -> Vec<Item> {
    let mut position = 0;
    let mut items = block(tokens, &mut position);
    // A stray `}` closes nothing: read on.
    while position < tokens.len() {
        position += 1;
        items.extend(block(tokens, &mut position));
    }
    items
}

fn block(tokens: &[Token], position: &mut usize) -> Vec<Item> {
    let mut items = Vec::new();
    let mut current: Vec<Token> = Vec::new();
    let mut depth = 0usize;
    while *position < tokens.len() {
        let token = &tokens[*position];
        if token.is("(") || token.is("[") {
            depth += 1;
        } else if token.is(")") || token.is("]") {
            depth = depth.saturating_sub(1);
        } else if depth == 0 && token.is(";") {
            *position += 1;
            if !current.is_empty() {
                items.push(Item::Statement(std::mem::take(&mut current)));
            }
            continue;
        } else if depth == 0 && token.is("}") {
            *position += 1;
            if !current.is_empty() {
                items.push(Item::Statement(current));
            }
            return items;
        } else if depth == 0 && token.is("{") {
            if expression_brace(&current) {
                // An initializer, a lambda's body or a switch expression: part of the statement.
                let mut braces = 0usize;
                while *position < tokens.len() {
                    let token = &tokens[*position];
                    if token.is("{") {
                        braces += 1;
                    } else if token.is("}") {
                        braces -= 1;
                    }
                    current.push(token.clone());
                    *position += 1;
                    if braces == 0 {
                        break;
                    }
                }
                continue;
            }
            *position += 1;
            let body = block(tokens, position);
            items.push(Item::Block {
                head: std::mem::take(&mut current),
                body,
            });
            continue;
        }
        current.push(token.clone());
        *position += 1;
    }
    if !current.is_empty() {
        items.push(Item::Statement(current));
    }
    items
}

/// Whether a `{` after `head` belongs to an expression rather than opening a block.
fn expression_brace(head: &[Token]) -> bool {
    let Some(first) = head.first() else {
        return false;
    };
    if ["return", "yield", "throw", "await"].iter().any(|word| first.keyword(word)) {
        return true;
    }
    let mut depth = 0usize;
    for (index, token) in head.iter().enumerate() {
        if token.is("(") || token.is("[") {
            depth += 1;
        } else if token.is(")") || token.is("]") {
            depth = depth.saturating_sub(1);
        } else if depth == 0 && token.keyword("where") {
            // A generic declaration's constraints (`where T : IProjectMetadata, new()`): its body is a block, unless
            // it is an expression body (`=> new Services { … }`).
            return head[index..].iter().any(|t| t.is("=>"));
        } else if depth == 0
            && (["=", "=>", "??=", "+=", "-=", "??"].iter().any(|op| token.is(op))
                || token.keyword("new")
                || (token.keyword("switch") && !first.keyword("switch")))
        {
            return true;
        }
    }
    false
}
