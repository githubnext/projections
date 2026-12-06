//! Method declarations: the helpers an AppHost calls, and its `Main`.

use super::Expr;
use super::{Item, closing, expression, find, split};
use crate::lexer::{Kind, Token};

/// A method declaration: its name, parameters and body (a block's items, or an expression body).
#[derive(Debug)]
pub(crate) struct Method<'a> {
    pub name: String,
    pub parameters: Vec<Parameter>,
    pub returns_void: bool,
    pub body: Body<'a>,
    /// Declared inside another method's body: a local function.
    pub local: bool,
}

#[derive(Debug)]
pub(crate) enum Body<'a> {
    Block(&'a [Item]),
    Expression(Expr),
}

#[derive(Debug)]
pub(crate) struct Parameter {
    pub name: String,
    /// `this`: the receiver of an extension method.
    pub receiver: bool,
    pub default: Option<Expr>,
}

const NOT_METHODS: [&str; 22] = [
    "if",
    "else",
    "while",
    "for",
    "foreach",
    "switch",
    "using",
    "lock",
    "catch",
    "return",
    "new",
    "await",
    "var",
    "fixed",
    "checked",
    "unchecked",
    "when",
    "throw",
    "nameof",
    "typeof",
    "sizeof",
    "default",
];

/// The method a block's head or an expression-bodied statement declares, if it declares one.
pub(crate) fn method<'a>(head: &[Token], body: Option<&'a [Item]>) -> Option<Method<'a>> {
    let first = head.first()?;
    if NOT_METHODS.iter().any(|word| first.keyword(word)) || first.is("(") {
        return None;
    }
    let open = head.iter().position(|t| t.is("("))?;
    // The name, possibly followed by a generic parameter list.
    let mut name_at = open.checked_sub(1)?;
    if head[name_at].is(">") {
        let mut depth = 0usize;
        loop {
            if head[name_at].is(">") {
                depth += 1;
            } else if head[name_at].is("<") {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            name_at = name_at.checked_sub(1)?;
        }
        name_at = name_at.checked_sub(1)?;
    }
    let name = head[name_at].ident()?;
    if NOT_METHODS.contains(&name) || name_at == 0 {
        return None;
    }
    // A declaration's name follows its return type (or a modifier), never a `.` or an operator.
    let before = &head[..name_at];
    let last = before.last()?;
    if !(last.kind == Kind::Ident || last.is(">") || last.is("]") || last.is("?"))
        || before.iter().any(|t| t.is("=") || t.is("=>") || t.is("("))
    {
        return None;
    }
    let close = closing(head, open)?;
    let parameters = if close == open + 1 {
        Vec::new()
    } else {
        split(&head[open + 1..close], ",").into_iter().filter_map(parameter).collect()
    };
    let returns_void = before.iter().any(|t| t.keyword("void")) || before.last().is_some_and(|t| t.keyword("Task"));
    let rest = &head[close + 1..];
    let body = match body {
        Some(items) => Body::Block(items),
        None => {
            let arrow = rest.iter().position(|t| t.is("=>"))?;
            Body::Expression(expression(&rest[arrow + 1..]))
        }
    };
    Some(Method {
        name: name.to_owned(),
        parameters,
        returns_void,
        body,
        local: false,
    })
}

fn parameter(tokens: &[Token]) -> Option<Parameter> {
    let (declaration, default) = match find(tokens, "=") {
        Some(equals) => (&tokens[..equals], Some(expression(&tokens[equals + 1..]))),
        None => (tokens, None),
    };
    let name = declaration.last()?.ident()?.to_owned();
    Some(Parameter {
        name,
        receiver: declaration.first().is_some_and(|t| t.keyword("this")),
        default,
    })
}
