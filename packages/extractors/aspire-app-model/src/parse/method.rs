//! Method declarations: the helpers an AppHost calls, and its `Main`.

use super::Expr;
use super::{Item, closing, expression, find, parameters, split};
use crate::lexer::{Kind, Token};

/// A method declaration: its name, parameters and body (a block's items, or an expression body).
#[derive(Debug)]
pub(crate) struct Method<'a> {
    pub name: String,
    /// Its type parameters (`TProject` of `AddService<TProject>(…)`), bound to a call's type arguments.
    pub generics: Vec<String>,
    pub parameters: Vec<Parameter>,
    pub returns_void: bool,
    pub body: Body<'a>,
    /// Declared inside another method's body: a local function.
    pub local: bool,
    /// The file declaring it.
    pub file: &'a str,
    /// An expression-bodied property (`string Name => service.Entry.Name;`), read when its receiver's member is.
    pub property: bool,
    /// The element names of the tuple type it returns (`(string Name, bool SendsMail)`), which name what it returns.
    pub tuple: Vec<String>,
}

#[derive(Debug)]
pub(crate) enum Body<'a> {
    Block(&'a [Item]),
    Expression(Expr),
}

#[derive(Clone, Debug)]
pub(crate) struct Parameter {
    pub name: String,
    /// Its type as written (`MonolithService`, `IResourceBuilder<T>`); empty when it has none (a lambda's).
    pub type_text: String,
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
    let mut generics = Vec::new();
    if head[name_at].is(">") {
        let end = name_at;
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
        generics = split(&head[name_at + 1..end], ",")
            .into_iter()
            .filter_map(|parameter| parameter.last()?.ident().map(str::to_owned))
            .collect();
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
        parameters(&head[open + 1..close]).into_iter().filter_map(parameter).collect()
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
        generics,
        parameters,
        returns_void,
        body,
        local: false,
        file: "",
        property: false,
        tuple: Vec::new(),
    })
}

/// The expression-bodied property a statement declares (`internal string Name => service.Entry.Name`), if it
/// declares one.
pub(crate) fn property<'a>(tokens: &[Token]) -> Option<Method<'a>> {
    let first = tokens.first()?;
    if NOT_METHODS.iter().any(|word| first.keyword(word)) {
        return None;
    }
    let arrow = find(tokens, "=>")?;
    let name = tokens.get(arrow.checked_sub(1)?)?.ident()?;
    let before = &tokens[..arrow - 1];
    let last = before.last()?;
    if !(last.kind == Kind::Ident || last.is(">") || last.is("]") || last.is("?") || last.is(")"))
        || before.iter().any(|t| t.is("=") || t.is("=>") || t.is("."))
    {
        return None;
    }
    // A tuple type names its elements: `(string Name, bool SendsMail) Entry`.
    let tuple = before
        .iter()
        .position(|t| t.is("("))
        .and_then(|open| Some((open, closing(before, open)?)))
        .map(|(open, close)| {
            split(&before[open + 1..close], ",")
                .into_iter()
                .filter_map(|element| element.last()?.ident().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    Some(Method {
        name: name.to_owned(),
        generics: Vec::new(),
        parameters: Vec::new(),
        returns_void: false,
        body: Body::Expression(expression(&tokens[arrow + 1..])),
        local: false,
        file: "",
        property: true,
        tuple,
    })
}

/// The receiver a C# 14 extension block's head declares (`extension(IDistributedApplicationBuilder builder)`), which
/// each instance member inside it is an extension method of.
pub(crate) fn extension_receiver(head: &[Token]) -> Option<Parameter> {
    if !head.iter().any(|t| t.keyword("extension")) {
        return None;
    }
    let at = head.iter().position(|t| t.keyword("extension"))?;
    let mut open = at + 1;
    // `extension<T>(IResourceBuilder<T> resource) where T : IResource`
    if head.get(open)?.is("<") {
        let mut depth = 0usize;
        loop {
            let token = head.get(open)?;
            if token.is("<") {
                depth += 1;
            } else if token.is(">") {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            open += 1;
        }
        open += 1;
    }
    if !head.get(open)?.is("(") {
        return None;
    }
    let close = closing(head, open)?;
    let mut receiver = parameter(head.get(open + 1..close)?)?;
    receiver.receiver = true;
    Some(receiver)
}

/// The type and parameter names of a primary constructor a declaration's head declares
/// (`record Services(IResourceBuilder<ProjectResource> Api, …)`): a positional record's properties.
pub(crate) fn primary_constructor(head: &[Token]) -> Option<(String, Vec<String>)> {
    let at = head
        .iter()
        .position(|t| t.keyword("record") || t.keyword("class") || t.keyword("struct"))?;
    let mut index = at + 1;
    // `record class`, `record struct`.
    if head.get(index).is_some_and(|t| t.keyword("class") || t.keyword("struct")) {
        index += 1;
    }
    let name = head.get(index)?.ident()?.to_owned();
    index += 1;
    if head.get(index)?.is("<") {
        let mut depth = 0usize;
        loop {
            let token = head.get(index)?;
            if token.is("<") {
                depth += 1;
            } else if token.is(">") {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            index += 1;
        }
        index += 1;
    }
    if !head.get(index)?.is("(") {
        return None;
    }
    let close = closing(head, index)?;
    let parameters = parameters(&head[index + 1..close])
        .into_iter()
        .filter_map(parameter)
        .map(|parameter| parameter.name)
        .collect();
    Some((name, parameters))
}

fn parameter(tokens: &[Token]) -> Option<Parameter> {
    let (declaration, default) = match find(tokens, "=") {
        Some(equals) => (&tokens[..equals], Some(expression(&tokens[equals + 1..]))),
        None => (tokens, None),
    };
    let name = declaration.last()?.ident()?.to_owned();
    let modifiers = ["this", "ref", "in", "out", "params", "scoped", "readonly"];
    let type_tokens: Vec<Token> = declaration[..declaration.len() - 1]
        .iter()
        .filter(|t| !modifiers.iter().any(|word| t.keyword(word)))
        .cloned()
        .collect();
    Some(Parameter {
        name,
        type_text: super::expr::text(&type_tokens),
        receiver: declaration.first().is_some_and(|t| t.keyword("this")),
        default,
    })
}
