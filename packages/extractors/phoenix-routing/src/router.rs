//! A Phoenix router's routes, evaluated as `Phoenix.Router` builds them:
//! scopes join their paths, aliases, helper prefixes and hosts, `pipe_through`
//! appends to the scope's pipelines, `resources` expands to its actions in
//! Phoenix's order, and `live` and `forward` route to their modules. Anything
//! that needs the compiled application is listed as unresolved, never guessed.

use projections_extractor_elixir_support::{Arg, Block, Expr, Kind, parse};

pub use dsl::{Dsl, Invocation, Macro};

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

/// The state a scope gives the routes inside it: its path, alias, helper prefix, pipelines, hosts, options, conditions
/// and live session.
#[derive(Clone, Default)]
pub struct Scope {
    path: Vec<String>,
    alias: Vec<String>,
    r#as: Vec<String>,
    pipes: Vec<String>,
    hosts: Vec<String>,
    options: Vec<String>,
    conditions: Vec<String>,
    live_session: Option<String>,
    /// The variables a `for` over literals binds, with their values as strings.
    bindings: Vec<(String, String)>,
}

/// A resource's actions, in the order Phoenix adds their routes.
const ACTIONS: [&str; 7] = ["index", "edit", "new", "show", "create", "update", "delete"];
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

/// Evaluates a router module's body with a router DSL ([`Dsl`]): what a DSL [`Macro`] works with.
pub struct Evaluator<'a> {
    path: &'a str,
    router: Router,
    dsl: &'a Dsl,
}

impl Evaluator<'_> {
    /// Records `expr` as a declaration whose routes aren't expanded, for `reason`, under `scope`'s conditions.
    pub fn unresolved(&mut self, expr: &Expr, reason: impl Into<String>, scope: &Scope) {
        self.router.unresolved.push(Unresolved {
            text: expr.text.clone(),
            reason: reason.into(),
            conditions: scope.conditions.clone(),
            source: self.path.to_owned(),
            line: expr.line,
        });
    }

    /// Evaluates the statements `body` in `scope`, which a `pipe_through` among them adds to.
    pub fn body(&mut self, body: &[Expr], scope: &mut Scope) {
        for statement in body {
            self.statement(statement, scope);
        }
    }

    /// Evaluates one statement as the DSL's macro of its name does: one the DSL lacks is evaluated as another
    /// library's macro ([`Evaluator::unknown`]).
    pub fn statement(&mut self, statement: &Expr, scope: &mut Scope) {
        if matches!(statement.kind, Kind::Attribute { .. }) {
            return;
        }
        let Some((name, args, block)) = statement.local_call() else {
            self.unresolved(statement, "Elixir the routes reader doesn't evaluate", scope);
            return;
        };
        let invocation = Invocation {
            statement,
            name,
            args,
            block,
        };
        match self.dsl.get(name).cloned() {
            Some(evaluate) => (evaluate.evaluate)(self, &invocation, scope),
            None => self.unknown(&invocation, scope),
        }
    }

    /// Another library's macro, which the router DSL doesn't know: with a block (such as a feature flag's), its routes
    /// are listed with the macro as their condition, since whether and how it includes them depends on the macro;
    /// without one, it is listed as unresolved.
    pub fn unknown(&mut self, invocation: &Invocation, scope: &Scope) {
        let (statement, name) = (invocation.statement, invocation.name);
        match invocation.block {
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
        }
    }

    /// Evaluates `elixir`, router DSL that `statement` stands for, in `scope`, as if it were written at `statement`'s
    /// line: every expression it holds, however many lines it spans, gives that line as its evidence. How a house
    /// macro says which Phoenix routes it draws.
    pub fn expand(&mut self, statement: &Expr, elixir: &str, scope: &mut Scope) -> anyhow::Result<()> {
        let mut body = parse(elixir, self.path)?;
        for expr in &mut body {
            at_line(expr, statement.line);
        }
        self.body(&body, scope);
        Ok(())
    }

    pub(crate) fn condition(&mut self, statement: &Expr, name: &str, args: &[Arg], block: Option<&Block>, scope: &Scope) {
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

    pub(crate) fn pipeline(&mut self, statement: &Expr, args: &[Arg], block: Option<&Block>, scope: &Scope) {
        let (Some(name), Some(block)) = (args.first().and_then(positional_atom), block) else {
            self.unresolved(statement, "a pipeline is a name and a block of plugs", scope);
            return;
        };
        let mut plugs = vec![];
        pipelines::collect_plugs(&block.body, &[], &mut plugs);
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
    routers_with(statements, path, &Dsl::phoenix())
}

/// The routers `statements` (a file's) define, evaluated with `dsl`.
pub fn routers_with(statements: &[Expr], path: &str, dsl: &Dsl) -> Vec<Router> {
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
                dsl,
            };
            evaluator.body(&block.body, &mut Scope::default());
            found.push(evaluator.router);
        } else {
            found.extend(routers_with(&block.body, path, dsl));
        }
    }
    found
}

/// Places `expr`, and everything in it, at `line`.
fn at_line(expr: &mut Expr, line: usize) {
    expr.line = line;
    let args = |args: &mut Vec<Arg>| {
        for arg in args {
            match arg {
                Arg::Positional(value) | Arg::Pair(_, value) => at_line(value, line),
            }
        }
    };
    match &mut expr.kind {
        Kind::Attribute { value: Some(value), .. } => at_line(value, line),
        Kind::List(items) | Kind::Tuple(items) => args(items),
        Kind::Map { r#struct, entries } => {
            if let Some(r#struct) = r#struct {
                at_line(r#struct, line);
            }
            args(entries);
        }
        Kind::Call(call) => {
            if let Some(receiver) = &mut call.receiver {
                at_line(receiver, line);
            }
            args(&mut call.args);
            if let Some(block) = &mut call.block {
                block.body.iter_mut().for_each(|inner| at_line(inner, line));
                for (_, section) in &mut block.sections {
                    section.iter_mut().for_each(|inner| at_line(inner, line));
                }
            }
        }
        Kind::Binary { left, right, .. } => {
            at_line(left, line);
            at_line(right, line);
        }
        Kind::Unary { operand, .. } => at_line(operand, line),
        Kind::Fn(clauses) => clauses.iter_mut().for_each(|inner| at_line(inner, line)),
        _ => {}
    }
}

mod dsl;
mod loops;
mod pipelines;
mod resources;
mod routes;
mod scope;
#[cfg(test)]
mod tests;
