//! A controller's handlers: each method a request method decorator (`@Get`, `@Post`, …) decorates, with what its other
//! decorators declare about the response.

use super::{Enhancers, METHODS, Nest, Paths, Versions};
use crate::scan::Method;
use crate::syntax::Expr;

/// A status code: a number, or the argument as written (`HttpStatus.NO_CONTENT`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Code(u64),
    Written(String),
}

impl Status {
    fn of(argument: &Expr) -> Self {
        match argument {
            Expr::Number(text) => text.parse().map_or_else(|_| Status::Written(text.clone()), Status::Code),
            other => Status::Written(other.written()),
        }
    }
}

/// What `@Redirect` declares: the URL (as written when it isn't a string) and the status code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Redirect {
    pub url: String,
    pub status: Option<Status>,
}

/// A handler: a controller method a request method decorator decorates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handler {
    /// The method's name.
    pub name: String,
    /// The line of its name.
    pub line: usize,
    /// The request method its decorator declares: `GET`, `POST`, … (`ALL` for `@All`).
    pub method: String,
    /// The decorator, as NestJS exports it: `Get`, `Sse`.
    pub decorator: String,
    pub paths: Paths,
    /// Its `@Version`, when it has one.
    pub versions: Option<Versions>,
    /// Its `@HttpCode`.
    pub status: Option<Status>,
    pub redirect: Option<Redirect>,
    /// Its `@Header` decorators', `Name: value`.
    pub headers: Vec<String>,
    /// Its `@Render` template.
    pub render: Option<String>,
    pub enhancers: Enhancers,
    /// Its parameters as written, their decorators included: `@Param('id') id: string`.
    pub parameters: Vec<String>,
    /// Its declared return type, as written.
    pub returns: Option<String>,
    /// Request method decorators after the first, which NestJS's first (outermost) one overrides, as written.
    pub overridden: Vec<String>,
    /// The class it is declared in and that class's file, when the controller inherits it.
    pub inherited: Option<(String, String)>,
    /// The method that overrides it without a request method decorator (`OrdersBase.list`), when one in the controller
    /// or a class between it and the controller does: NestJS then reads that method, which declares no route.
    pub shadowed: Option<String>,
}

/// A string argument's value, or the argument as written.
fn text(argument: Option<&Expr>) -> String {
    argument.map_or_else(String::new, |argument| {
        argument.as_str().map_or_else(|| argument.written(), str::to_owned)
    })
}

/// The request method decorator NestJS exports as `export`, and the method it declares.
fn route(export: Option<&str>) -> Option<(&'static str, &'static str)> {
    METHODS.iter().find(|(name, _)| Some(*name) == export).copied()
}

/// The handler `method` is, when a request method decorator decorates it and it isn't static.
pub fn handler(method: &Method, nest: &Nest) -> Option<Handler> {
    if method.is_static {
        return None;
    }
    let (index, (decorator, request)) = method
        .decorators
        .iter()
        .enumerate()
        .find_map(|(index, decorator)| route(nest.export(&decorator.name)).map(|found| (index, found)))?;
    let arguments = |index: usize| method.decorators[index].arguments.as_deref().unwrap_or_default();
    let mut handler = Handler {
        name: method.name.clone(),
        line: method.line,
        method: request.to_owned(),
        decorator: decorator.to_owned(),
        paths: Paths::of(arguments(index).first()),
        versions: None,
        status: None,
        redirect: None,
        headers: Vec::new(),
        render: None,
        enhancers: Enhancers::default(),
        parameters: method.parameters.iter().map(|parameter| parameter.written()).collect(),
        returns: method.returns.clone(),
        overridden: Vec::new(),
        inherited: None,
        shadowed: None,
    };
    for (other, found) in method.decorators.iter().enumerate().filter(|(other, _)| *other != index) {
        let export = nest.export(&found.name);
        let arguments = arguments(other);
        match export {
            Some(export) if route(Some(export)).is_some() => handler.overridden.push(found.text.clone()),
            Some("Version") => handler.versions = arguments.first().map(Versions::of),
            Some("HttpCode") => handler.status = arguments.first().map(Status::of),
            Some("Redirect") => {
                handler.redirect = Some(Redirect {
                    url: text(arguments.first()),
                    status: arguments.get(1).map(Status::of),
                })
            }
            Some("Header") => handler
                .headers
                .push(format!("{}: {}", text(arguments.first()), text(arguments.get(1)))),
            Some("Render") => handler.render = Some(text(arguments.first())),
            _ if handler.enhancers.add(found, export) => {}
            _ => handler.enhancers.decorators.push(found.text.clone()),
        }
    }
    Some(handler)
}
