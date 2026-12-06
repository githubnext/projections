//! A Phoenix router's routes, evaluated as `Phoenix.Router` builds them:
//! scopes join their paths, aliases, helper prefixes and hosts, `pipe_through`
//! appends to the scope's pipelines, `resources` expands to its actions in
//! Phoenix's order, and `live` and `forward` route to their modules. Anything
//! that needs the compiled application is listed as unresolved, never guessed.

use projections_extractor_elixir_support::{Arg, Block, Expr, Kind};

/// What a route reaches.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// A controller (or any plug) and its action.
    Controller,
    /// A LiveView and its live action.
    Live,
    /// A plug every request under the path is forwarded to.
    Forward,
}

#[derive(Clone, Debug)]
pub struct Route {
    pub target: Target,
    /// `GET`, `POST`, ..., or `ANY` for `match :*` and `forward`.
    pub verb: String,
    pub path: String,
    /// The controller, LiveView or plug, joined with its scope's alias.
    pub module: Option<String>,
    /// The action (`:index`) or, for a forward, the plug's options, as written.
    pub action: Option<String>,
    /// The helper name an `as:` gives it, prefixed by its scopes'.
    pub name: Option<String>,
    /// The pipelines (by name) and plug modules it goes through, in order.
    pub pipelines: Vec<String>,
    pub live_session: Option<String>,
    pub hosts: Vec<String>,
    /// Its other options and its scopes' (`private:`, `assigns:`, `log:`, `metadata:`), as written.
    pub options: Vec<String>,
    /// The conditions it is declared under, as written (`if Application.compile_env(:shop, :dev_routes)`).
    pub conditions: Vec<String>,
    pub source: String,
    pub line: usize,
}

/// A named pipeline and its plugs, in order.
#[derive(Clone, Debug)]
pub struct Pipeline {
    pub name: String,
    /// Each plug as written after `plug`, with any condition it is under.
    pub plugs: Vec<String>,
    pub conditions: Vec<String>,
    pub source: String,
    pub line: usize,
}

/// A `live_session` and its options.
#[derive(Clone, Debug)]
pub struct LiveSession {
    pub name: String,
    pub options: Vec<String>,
    pub conditions: Vec<String>,
    pub source: String,
    pub line: usize,
}

/// A declaration the reader can't expand without compiling the application.
#[derive(Clone, Debug)]
pub struct Unresolved {
    pub text: String,
    pub reason: String,
    pub conditions: Vec<String>,
    pub source: String,
    pub line: usize,
}

/// One router module's routes and what they go through.
#[derive(Debug, Default)]
pub struct Router {
    pub module: String,
    pub routes: Vec<Route>,
    pub pipelines: Vec<Pipeline>,
    pub live_sessions: Vec<LiveSession>,
    pub unresolved: Vec<Unresolved>,
}

/// The state a scope gives the routes inside it.
#[derive(Clone, Default)]
struct Scope {
    path: Vec<String>,
    alias: Vec<String>,
    r#as: Vec<String>,
    pipes: Vec<String>,
    hosts: Vec<String>,
    options: Vec<String>,
    conditions: Vec<String>,
    live_session: Option<String>,
}

const VERBS: [&str; 9] = ["get", "post", "put", "patch", "delete", "options", "connect", "trace", "head"];
/// A resource's actions, in the order Phoenix adds their routes.
const ACTIONS: [&str; 7] = ["index", "edit", "new", "show", "create", "update", "delete"];
/// Module-level declarations that define no routes.
const QUIET: [&str; 14] = [
    "use",
    "import",
    "alias",
    "require",
    "def",
    "defp",
    "defmacro",
    "defmacrop",
    "defdelegate",
    "defstruct",
    "defoverridable",
    "defmodule",
    "defguard",
    "defguardp",
];

/// `MyAppWeb.UserController` to `user`, as `Phoenix.Naming.resource_name` names a resource.
pub fn resource_name(module: &str, suffix: &str) -> String {
    let last = module.rsplit('.').next().unwrap_or(module);
    underscore(last.strip_suffix(suffix).unwrap_or(last))
}

/// `UserProfile` to `user_profile` and `HTTPClient` to `http_client`, as `Macro.underscore` writes them.
pub fn underscore(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::new();
    for (index, c) in chars.iter().enumerate() {
        if c.is_uppercase() {
            let previous = index.checked_sub(1).map(|i| chars[i]);
            let next = chars.get(index + 1);
            let boundary = previous.is_some_and(|p| p.is_lowercase() || p.is_ascii_digit())
                || (previous.is_some_and(char::is_uppercase) && next.is_some_and(|n| n.is_lowercase()));
            if boundary && !out.ends_with('_') {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(*c);
        }
    }
    out
}

fn segments(path: &str) -> Vec<String> {
    path.split('/').filter(|s| !s.is_empty()).map(str::to_owned).collect()
}

/// Positional arguments, and the keyword pairs that trail them.
fn split(args: &[Arg]) -> (Vec<&Expr>, Vec<(&str, &Expr)>) {
    let mut positional = vec![];
    let mut pairs = vec![];
    for arg in args {
        match arg {
            Arg::Positional(expr) => positional.push(expr),
            Arg::Pair(key, value) => pairs.push((key.as_str(), value)),
        }
    }
    (positional, pairs)
}

/// A keyword list given as a positional list literal (`[as: :root]`), as pairs.
fn pairs_of(expr: &Expr) -> Option<Vec<(&str, &Expr)>> {
    expr.list()?
        .iter()
        .map(|item| match item {
            Arg::Pair(key, value) => Some((key.as_str(), value)),
            Arg::Positional(_) => None,
        })
        .collect()
}

/// An atom as Elixir writes it: `:index`.
fn atom(name: &str) -> String {
    if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '?' | '!' | '@')) {
        format!(":{name}")
    } else {
        format!(":{name:?}")
    }
}

/// Pairs as a keyword list's text: `key: value, ...`.
fn keywords(pairs: &[(&str, &Expr)]) -> String {
    pairs
        .iter()
        .map(|(key, value)| format!("{key}: {}", value.compact()))
        .collect::<Vec<_>>()
        .join(", ")
}

struct Evaluator<'a> {
    path: &'a str,
    router: Router,
}

impl Evaluator<'_> {
    fn unresolved(&mut self, expr: &Expr, reason: impl Into<String>, scope: &Scope) {
        self.router.unresolved.push(Unresolved {
            text: expr.text.clone(),
            reason: reason.into(),
            conditions: scope.conditions.clone(),
            source: self.path.to_owned(),
            line: expr.line,
        });
    }

    fn body(&mut self, body: &[Expr], scope: &mut Scope) {
        for statement in body {
            self.statement(statement, scope);
        }
    }

    fn statement(&mut self, statement: &Expr, scope: &mut Scope) {
        if matches!(statement.kind, Kind::Attribute { .. }) {
            return;
        }
        let Some((name, args, block)) = statement.local_call() else {
            self.unresolved(statement, "Elixir the routes reader doesn't evaluate", scope);
            return;
        };
        match name {
            "pipeline" => self.pipeline(statement, args, block, scope),
            "pipe_through" => match args {
                [Arg::Positional(pipes)] => match pipelines(pipes) {
                    Some(pipes) => scope.pipes.extend(pipes),
                    None => self.unresolved(statement, "the pipelines are computed", scope),
                },
                _ => self.unresolved(statement, "pipe_through takes one pipeline or a list of them", scope),
            },
            "scope" => self.scope(statement, args, block, scope),
            "live_session" => self.live_session(statement, args, block, scope),
            "resources" => self.resources(statement, args, block, scope),
            "live" => self.live(statement, args, scope),
            "forward" => self.forward(statement, args, scope),
            "match" => match args.first() {
                Some(Arg::Positional(verb)) => match verb.atom() {
                    Some(atom) => {
                        let verb = if atom == "*" { "ANY".to_owned() } else { atom.to_uppercase() };
                        self.route(statement, &verb, &args[1..], scope);
                    }
                    None => self.unresolved(statement, "the verb is computed", scope),
                },
                _ => self.unresolved(statement, "match takes a verb, a path, a plug and its options", scope),
            },
            verb if VERBS.contains(&verb) => self.route(statement, &verb.to_uppercase(), args, scope),
            "if" | "unless" => self.condition(statement, name, args, block, scope),
            "plug" => self.unresolved(statement, "a plug outside a pipeline", scope),
            _ if QUIET.contains(&name) => {}
            _ => match block {
                // Another macro's block, such as a feature flag's: its routes are listed with the macro as their
                // condition, since whether and how it includes them depends on the macro.
                Some(block) => {
                    let head = statement.text.lines().next().unwrap_or_default().trim();
                    let head = head.strip_suffix(" do").unwrap_or(head);
                    let mut inner = scope.clone();
                    inner.conditions.push(format!("within {head}"));
                    self.body(&block.body, &mut inner);
                    for (section, body) in &block.sections {
                        let mut inner = scope.clone();
                        inner.conditions.push(format!("within {head} {section}"));
                        self.body(body, &mut inner);
                    }
                }
                None => self.unresolved(statement, format!("`{name}` isn't part of Phoenix's router"), scope),
            },
        }
    }

    fn condition(&mut self, statement: &Expr, name: &str, args: &[Arg], block: Option<&Block>, scope: &Scope) {
        let (Some(Arg::Positional(test)), Some(block)) = (args.first(), block) else {
            self.unresolved(statement, format!("`{name}` without a block"), scope);
            return;
        };
        let negated = if name == "if" { "unless" } else { "if" };
        let mut then = scope.clone();
        then.conditions.push(format!("{name} {}", test.compact()));
        self.body(&block.body, &mut then);
        if let Some(otherwise) = block.section("else") {
            let mut inner = scope.clone();
            inner.conditions.push(format!("{negated} {}", test.compact()));
            self.body(otherwise, &mut inner);
        }
    }

    fn pipeline(&mut self, statement: &Expr, args: &[Arg], block: Option<&Block>, scope: &Scope) {
        let (Some(name), Some(block)) = (args.first().and_then(positional_atom), block) else {
            self.unresolved(statement, "a pipeline is a name and a block of plugs", scope);
            return;
        };
        let mut plugs = vec![];
        collect_plugs(&block.body, &[], &mut plugs);
        self.router.pipelines.push(Pipeline {
            name: name.to_owned(),
            plugs,
            conditions: scope.conditions.clone(),
            source: self.path.to_owned(),
            line: statement.line,
        });
    }
}

/// The pipelines and plug modules a `pipe_through` names: one, or a list of them.
fn pipelines(expr: &Expr) -> Option<Vec<String>> {
    let one = |expr: &Expr| expr.atom().or(expr.alias()).map(str::to_owned);
    match expr.list() {
        Some(items) => items
            .iter()
            .map(|item| match item {
                Arg::Positional(expr) => one(expr),
                Arg::Pair(..) => None,
            })
            .collect(),
        None => one(expr).map(|pipe| vec![pipe]),
    }
}

fn keyword_value<'a>(pairs: &[(&str, &'a Expr)], key: &str) -> Option<&'a Expr> {
    pairs.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

fn positional_atom(arg: &Arg) -> Option<&str> {
    match arg {
        Arg::Positional(expr) => expr.atom(),
        Arg::Pair(..) => None,
    }
}

/// The plugs a pipeline's statements add, each with the conditions it is under.
fn collect_plugs(body: &[Expr], conditions: &[String], plugs: &mut Vec<String>) {
    let suffix = |text: String| {
        if conditions.is_empty() {
            text
        } else {
            format!("{text} ({})", conditions.join(", "))
        }
    };
    for statement in body {
        match statement.local_call() {
            Some(("plug", args, None)) if !args.is_empty() => {
                let text = statement.compact();
                let text = text.strip_prefix("plug").unwrap_or(&text).trim();
                let text = text.strip_prefix('(').and_then(|t| t.strip_suffix(')')).unwrap_or(text);
                plugs.push(suffix(text.to_owned()));
            }
            Some((name @ ("if" | "unless"), [Arg::Positional(test)], Some(block))) => {
                let mut inner = conditions.to_vec();
                inner.push(format!("{name} {}", test.compact()));
                collect_plugs(&block.body, &inner, plugs);
                if let Some(otherwise) = block.section("else") {
                    let mut inner = conditions.to_vec();
                    let negated = if name == "if" { "unless" } else { "if" };
                    inner.push(format!("{negated} {}", test.compact()));
                    collect_plugs(otherwise, &inner, plugs);
                }
            }
            _ => plugs.push(suffix(statement.compact())),
        }
    }
}

/// Whether a module's body makes it a Phoenix router: `use Phoenix.Router` or `use MyAppWeb, :router`.
fn is_router(body: &[Expr]) -> bool {
    body.iter().any(|statement| match statement.local_call() {
        Some(("use", args, _)) => match args {
            [Arg::Positional(module), ..] if module.alias() == Some("Phoenix.Router") => true,
            [Arg::Positional(_), Arg::Positional(kind), ..] => kind.atom() == Some("router"),
            _ => false,
        },
        _ => false,
    })
}

/// The routers `statements` (a file's) define: each module that uses `Phoenix.Router`, at any depth.
pub fn routers(statements: &[Expr], path: &str) -> Vec<Router> {
    let mut found = vec![];
    for statement in statements {
        let Some(("defmodule", [Arg::Positional(name), ..], Some(block))) = statement.local_call() else {
            continue;
        };
        if is_router(&block.body) {
            let mut evaluator = Evaluator {
                path,
                router: Router {
                    module: name.alias().map_or_else(|| name.compact(), str::to_owned),
                    ..Router::default()
                },
            };
            evaluator.body(&block.body, &mut Scope::default());
            found.push(evaluator.router);
        } else {
            found.extend(routers(&block.body, path));
        }
    }
    found
}

mod resources;
mod routes;
mod scope;
#[cfg(test)]
mod tests;
