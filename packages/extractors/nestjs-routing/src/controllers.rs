//! NestJS controllers as their decorators declare them: a class decorated with `@nestjs/common`'s `@Controller`, its
//! path, version and host, and each handler method's request method and path, with the guards, interceptors, pipes,
//! filters and other decorators on the class and the method. Arguments are read only when they are literals; anything
//! else is kept as written, for [`crate::routes`] to list as unresolved where it decides a path.

mod handlers;

pub use handlers::{Handler, Redirect, Status, handler};

use crate::scan::{Class, Decorator, Import};
use crate::syntax::Expr;
use std::collections::{BTreeMap, BTreeSet};

/// The package whose exports NestJS's decorators are.
pub const NEST_COMMON: &str = "@nestjs/common";

/// The packages whose exports are NestJS's decorators, as the built-in reads them: [`NEST_COMMON`]. A team whose own
/// package re-exports them adds it, and makes the controllers and applications stages with the list
/// ([`crate::controllers_stage`], [`crate::applications`]).
pub fn nest_packages() -> Vec<String> {
    vec![NEST_COMMON.to_owned()]
}

/// The package whose exports `NestFactory` and `RouterModule` are.
pub const NEST_CORE: &str = "@nestjs/core";

/// The request method decorators and the method each declares (`@Sse` declares a `GET` that streams events).
pub const METHODS: [(&str, &str); 17] = [
    ("Get", "GET"),
    ("Post", "POST"),
    ("Put", "PUT"),
    ("Patch", "PATCH"),
    ("Delete", "DELETE"),
    ("Options", "OPTIONS"),
    ("Head", "HEAD"),
    ("All", "ALL"),
    ("Search", "SEARCH"),
    ("Propfind", "PROPFIND"),
    ("Proppatch", "PROPPATCH"),
    ("Mkcol", "MKCOL"),
    ("Copy", "COPY"),
    ("Move", "MOVE"),
    ("Lock", "LOCK"),
    ("Unlock", "UNLOCK"),
    ("Sse", "GET"),
];

/// What a file's names stand for among the exports of NestJS's packages: `Get` for `import {Get} from
/// '@nestjs/common'`, `Get` for `common.Get` with `import * as common from '@nestjs/common'`.
#[derive(Clone, Debug, Default)]
pub struct Nest {
    named: BTreeMap<String, String>,
    namespaces: BTreeSet<String>,
}

impl Nest {
    /// The names `imports` bind to the exports of `packages`.
    pub fn of(imports: &[Import], packages: &[String]) -> Self {
        let mut nest = Nest::default();
        for import in imports.iter().filter(|import| packages.contains(&import.source)) {
            match import.imported.as_str() {
                "*" => {
                    nest.namespaces.insert(import.local.clone());
                }
                "default" => {}
                imported => {
                    nest.named.insert(import.local.clone(), imported.to_owned());
                }
            }
        }
        nest
    }

    /// The export a name as written (`Get`, `common.Get`) stands for, when it is one of NestJS's.
    pub fn export<'n>(&'n self, name: &'n str) -> Option<&'n str> {
        match name.split_once('.') {
            Some((namespace, export)) if self.namespaces.contains(namespace) && !export.contains('.') => Some(export),
            Some(_) => None,
            None => self.named.get(name).map(String::as_str),
        }
    }

    /// Whether `decorator` is NestJS's `export`.
    pub fn is(&self, decorator: &Decorator, export: &str) -> bool {
        self.export(&decorator.name) == Some(export)
    }
}

/// A path argument: the paths it lists, or, when it isn't a string or an array of strings, the argument as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Paths {
    Listed(Vec<String>),
    Computed(String),
}

impl Paths {
    /// The paths a decorator's first argument gives: none (`@Get()`) or an empty array is the empty path.
    pub fn of(argument: Option<&Expr>) -> Self {
        match argument {
            None => Paths::Listed(vec![String::new()]),
            Some(Expr::Str(path)) => Paths::Listed(vec![path.clone()]),
            Some(Expr::Array(items)) if items.is_empty() => Paths::Listed(vec![String::new()]),
            Some(Expr::Array(items)) if items.iter().all(|item| item.as_str().is_some()) => {
                Paths::Listed(items.iter().filter_map(Expr::as_str).map(str::to_owned).collect())
            }
            Some(other) => Paths::Computed(other.written()),
        }
    }
}

/// One version a controller or handler declares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Version {
    /// `VERSION_NEUTRAL`: served whatever version a request asks for.
    Neutral,
    Named(String),
}

impl Version {
    /// How it is recorded: its name, or `VERSION_NEUTRAL`.
    pub fn name(&self) -> &str {
        match self {
            Version::Neutral => "VERSION_NEUTRAL",
            Version::Named(name) => name,
        }
    }
}

/// The versions a `version` option or `@Version` gives, or, when they aren't strings and `VERSION_NEUTRAL`, the
/// argument as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Versions {
    Listed(Vec<Version>),
    Computed(String),
}

fn neutral(text: &str) -> bool {
    text == "VERSION_NEUTRAL" || text.ends_with(".VERSION_NEUTRAL")
}

impl Versions {
    pub fn of(argument: &Expr) -> Self {
        let version = |item: &Expr| match item {
            Expr::Str(name) => Some(Version::Named(name.clone())),
            Expr::Other(text) if neutral(text) => Some(Version::Neutral),
            _ => None,
        };
        let listed: Option<Vec<Version>> = match argument {
            Expr::Array(items) => items.iter().map(version).collect(),
            item => version(item).map(|version| vec![version]),
        };
        listed.map_or_else(|| Versions::Computed(argument.written()), Versions::Listed)
    }
}

/// The guards, interceptors, pipes and exception filters `@UseGuards`, `@UseInterceptors`, `@UsePipes` and
/// `@UseFilters` bind, each as written, and every other decorator, as written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Enhancers {
    pub guards: Vec<String>,
    pub interceptors: Vec<String>,
    pub pipes: Vec<String>,
    pub filters: Vec<String>,
    /// The other decorators (`@Roles('admin')`, `@ApiTags('orders')`), as written.
    pub decorators: Vec<String>,
}

impl Enhancers {
    /// Adds what `decorator`, NestJS's `export` when it is one of its, binds; false when it binds no enhancer.
    pub fn add(&mut self, decorator: &Decorator, export: Option<&str>) -> bool {
        let list = match export {
            Some("UseGuards") => &mut self.guards,
            Some("UseInterceptors") => &mut self.interceptors,
            Some("UsePipes") => &mut self.pipes,
            Some("UseFilters") => &mut self.filters,
            _ => return false,
        };
        list.extend(decorator.arguments.iter().flatten().map(Expr::written));
        true
    }

    /// The class's, then the method's.
    pub fn then(&self, method: &Enhancers) -> Enhancers {
        let join = |class: &[String], method: &[String]| class.iter().chain(method).cloned().collect();
        Enhancers {
            guards: join(&self.guards, &method.guards),
            interceptors: join(&self.interceptors, &method.interceptors),
            pipes: join(&self.pipes, &method.pipes),
            filters: join(&self.filters, &method.filters),
            decorators: join(&self.decorators, &method.decorators),
        }
    }
}

/// A controller: a class `@Controller` decorates, with its handlers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Controller {
    pub class: String,
    /// Its file, relative to the project.
    pub file: String,
    /// The line of its `class` keyword.
    pub line: usize,
    pub paths: Paths,
    /// Its `version` option, when it has one.
    pub versions: Option<Versions>,
    /// Its `host` option's hosts, as written when they aren't strings.
    pub hosts: Vec<String>,
    pub enhancers: Enhancers,
    pub handlers: Vec<Handler>,
}

impl Controller {
    /// The controller `class` is, when NestJS's `@Controller` decorates it.
    pub fn read(file: &str, class: &Class, nest: &Nest) -> Option<Controller> {
        let decorator = class.decorators.iter().find(|decorator| nest.is(decorator, "Controller"))?;
        Some(Controller::with(file, class, nest, decorator))
    }

    /// The controller `class` is with `decorator` read as its `@Controller`: a team's own controller decorator that
    /// takes the same arguments reads as NestJS's. Its other decorators are the class's enhancers.
    pub fn with(file: &str, class: &Class, nest: &Nest, decorator: &Decorator) -> Controller {
        let argument = decorator.arguments.as_ref().and_then(|arguments| arguments.first());
        let mut controller = Controller {
            class: class.name.clone(),
            file: file.to_owned(),
            line: class.line,
            paths: Paths::of(argument),
            versions: None,
            hosts: Vec::new(),
            enhancers: Enhancers::default(),
            handlers: Vec::new(),
        };
        // A spread may set any option, so an option a spread may set is computed, never its default.
        if let Some(options @ Expr::Object(_)) = argument {
            controller.paths = options.property("path").map_or_else(Paths::Computed, Paths::of);
            controller.versions = match options.property("version") {
                Ok(version) => version.map(Versions::of),
                Err(text) => Some(Versions::Computed(text)),
            };
            controller.hosts = match options.property("host") {
                Ok(Some(Expr::Array(hosts))) => hosts.iter().map(host).collect(),
                Ok(Some(one)) => vec![host(one)],
                Ok(None) => Vec::new(),
                Err(text) => vec![text],
            };
        }
        for other in class.decorators.iter().filter(|other| !std::ptr::eq(*other, decorator)) {
            if !controller.enhancers.add(other, nest.export(&other.name)) {
                controller.enhancers.decorators.push(other.text.clone());
            }
        }
        controller.handlers = class.methods.iter().filter_map(|method| handler(method, nest)).collect();
        controller
    }
}

fn host(host: &Expr) -> String {
    host.as_str().map_or_else(|| host.written(), str::to_owned)
}
