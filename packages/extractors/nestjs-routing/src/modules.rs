//! The paths `RouterModule.register` gives modules, and the controllers each `@Module` declares, so a controller's
//! routes are under its module's path, as NestJS's router puts them. Modules and controllers are matched by class name.

use crate::controllers::Nest;
use crate::scan::{Call, Scanned};
use crate::syntax::Expr;

/// The controllers a `@Module` declares: their class names, and the entries that aren't a class name, as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    pub class: String,
    pub file: String,
    pub line: usize,
    pub controllers: Vec<String>,
    pub unread: Vec<String>,
}

/// The path `RouterModule.register` gives a module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModulePath {
    pub module: String,
    pub path: String,
    /// The file and line of the `RouterModule.register` call.
    pub file: String,
    pub line: usize,
}

/// The modules `scanned`, the file at `file`, declares with NestJS's `@Module`.
pub fn modules(file: &str, scanned: &Scanned, nest: &Nest) -> Vec<Module> {
    let mut found = Vec::new();
    for class in &scanned.classes {
        let Some(decorator) = class.decorators.iter().find(|decorator| nest.is(decorator, "Module")) else {
            continue;
        };
        let mut module = Module {
            class: class.name.clone(),
            file: file.to_owned(),
            line: class.line,
            controllers: Vec::new(),
            unread: Vec::new(),
        };
        let metadata = decorator.arguments.as_ref().and_then(|arguments| arguments.first());
        match metadata.map(|metadata| metadata.property("controllers")) {
            Some(Ok(Some(Expr::Array(items)))) => {
                for item in items {
                    match item {
                        Expr::Other(name) if identifier(name) => module.controllers.push(name.clone()),
                        other => module.unread.push(other.written()),
                    }
                }
            }
            Some(Ok(Some(other))) => module.unread.push(other.written()),
            Some(Err(text)) => module.unread.push(text),
            Some(Ok(None)) | None => {}
        }
        found.push(module);
    }
    found
}

fn identifier(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c == '_' || c == '$' || c.is_alphanumeric())
}

/// Whether `call` registers routes for modules: `register` on what `core`, its file's names for `@nestjs/core`'s
/// exports, says is `RouterModule` (`RouterModule.register`, `R.register` after `RouterModule as R`,
/// `core.RouterModule.register`).
pub fn registers(call: &Call, core: &Nest) -> bool {
    call.method() == "register" && core.export(call.receiver()) == Some("RouterModule")
}

/// The paths a `RouterModule.register` call gives modules, as NestJS flattens its routes: a route's children are
/// under its path, and a module listed as a child has its parent's path. An error says what can't be read.
pub fn module_paths(file: &str, call: &Call) -> Result<Vec<ModulePath>, String> {
    let Some(Expr::Array(routes)) = call.arguments.first() else {
        return Err("the routes are computed".to_owned());
    };
    let mut paths = Vec::new();
    flatten(routes, "", &mut paths)?;
    Ok(paths
        .into_iter()
        .map(|(module, path)| ModulePath {
            module,
            path,
            file: file.to_owned(),
            line: call.line,
        })
        .collect())
}

fn join(parent: &str, path: &str) -> String {
    [parent, path]
        .iter()
        .map(|part| part.trim_matches('/'))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("/")
}

fn flatten(routes: &[Expr], parent: &str, paths: &mut Vec<(String, String)>) -> Result<(), String> {
    for route in routes {
        let Expr::Object(_) = route else {
            return Err(format!("a route isn't an object literal: {}", route.written()));
        };
        let path = match route.property("path") {
            Ok(Some(Expr::Str(path))) => join(parent, path),
            Ok(Some(other)) => return Err(format!("a route's path is computed: {}", other.written())),
            Err(text) => return Err(format!("a route's path is computed: {text}")),
            Ok(None) => parent.to_owned(),
        };
        match route.property("module") {
            Ok(Some(Expr::Other(module))) if identifier(module) => paths.push((module.clone(), path.clone())),
            Ok(Some(other)) => return Err(format!("a route's module isn't a class name: {}", other.written())),
            Err(text) => return Err(format!("a route's module is computed: {text}")),
            Ok(None) => {}
        }
        match route.property("children") {
            Ok(Some(Expr::Array(children))) => {
                for child in children {
                    match child {
                        Expr::Other(module) if identifier(module) => paths.push((module.clone(), path.clone())),
                        child => flatten(std::slice::from_ref(child), &path, paths)?,
                    }
                }
            }
            Ok(Some(other)) => return Err(format!("a route's children are computed: {}", other.written())),
            Err(text) => return Err(format!("a route's children are computed: {text}")),
            Ok(None) => {}
        }
    }
    Ok(())
}
