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

    fn scope(&mut self, statement: &Expr, args: &[Arg], block: Option<&Block>, outer: &Scope) {
        let Some(block) = block else {
            self.unresolved(statement, "a scope without a block", outer);
            return;
        };
        let (positional, mut pairs) = split(args);
        let mut path = None;
        let mut alias = None;
        // `scope path`, `scope path, Alias`, `scope path, options`, `scope path, Alias, options` or `scope options`.
        let options = match positional.as_slice() {
            [] => None,
            [first] if first.string().is_none() => Some(*first),
            [first, rest @ ..] if first.string().is_some() && rest.len() <= 2 => {
                path = first.string().map(str::to_owned);
                match rest {
                    [] => None,
                    [second] if second.alias().is_some() => {
                        alias = second.alias().map(str::to_owned);
                        None
                    }
                    [second] => Some(*second),
                    [second, third] if second.alias().is_some() => {
                        alias = second.alias().map(str::to_owned);
                        Some(*third)
                    }
                    _ => return self.unresolved(statement, "the scope's alias is computed", outer),
                }
            }
            _ => return self.unresolved(statement, "the scope's path is computed", outer),
        };
        if let Some(options) = options {
            match pairs_of(options) {
                Some(options) => pairs.extend(options),
                None => return self.unresolved(statement, "the scope's options are computed", outer),
            }
        }
        let mut scope = outer.clone();
        let mut alias_reset = false;
        for (key, value) in pairs {
            match key {
                "path" => match value.string() {
                    Some(value) => path = Some(value.to_owned()),
                    None => return self.unresolved(statement, "the scope's path is computed", outer),
                },
                "alias" if value.bool() == Some(false) => alias_reset = true,
                "alias" => match value.alias() {
                    Some(value) => alias = Some(value.to_owned()),
                    None => return self.unresolved(statement, "the scope's alias is computed", outer),
                },
                "as" if value.bool() == Some(false) => scope.r#as.clear(),
                "as" => match value.atom().or(value.string()) {
                    Some(value) => scope.r#as.push(value.to_owned()),
                    None => return self.unresolved(statement, "the scope's helper prefix is computed", outer),
                },
                "host" => match hosts(value) {
                    Some(hosts) => scope.hosts = hosts,
                    None => return self.unresolved(statement, "the scope's host is computed", outer),
                },
                _ => scope.options.push(format!("{key}: {}", value.compact())),
            }
        }
        if let Some(path) = path {
            scope.path.extend(segments(&path));
        }
        if alias_reset {
            scope.alias.clear();
        } else if let Some(alias) = alias {
            scope.alias.push(alias);
        }
        self.body(&block.body, &mut scope);
    }

    fn live_session(&mut self, statement: &Expr, args: &[Arg], block: Option<&Block>, outer: &Scope) {
        let (Some(name), Some(block)) = (args.first().and_then(positional_atom), block) else {
            self.unresolved(statement, "a live_session is a name, options and a block", outer);
            return;
        };
        let (positional, mut pairs) = split(&args[1..]);
        if let Some(options) = positional.first() {
            match pairs_of(options) {
                Some(options) => pairs.extend(options),
                None => return self.unresolved(statement, "the live_session's options are computed", outer),
            }
        }
        self.router.live_sessions.push(LiveSession {
            name: name.to_owned(),
            options: pairs.iter().map(|(key, value)| format!("{key}: {}", value.compact())).collect(),
            conditions: outer.conditions.clone(),
            source: self.path.to_owned(),
            line: statement.line,
        });
        let mut scope = outer.clone();
        scope.live_session = Some(name.to_owned());
        self.body(&block.body, &mut scope);
    }

    /// A route's path joined with its scope's, or why it can't be.
    fn path(&self, expr: Option<&Expr>, scope: &Scope) -> Result<String, &'static str> {
        let Some(expr) = expr else {
            return Err("the path is missing");
        };
        let Some(path) = expr.string() else {
            return Err("the path is computed");
        };
        let mut joined = scope.path.clone();
        joined.extend(segments(path));
        Ok(format!("/{}", joined.join("/")))
    }

    /// A plug or controller module joined with its scope's alias, as written when it isn't an alias.
    fn module(&self, expr: &Expr, scope: &Scope, alias: bool) -> String {
        match expr.alias() {
            Some(module) if alias && !scope.alias.is_empty() => format!("{}.{module}", scope.alias.join(".")),
            Some(module) => module.to_owned(),
            None => expr.compact(),
        }
    }

    fn helper(&self, scope: &Scope, r#as: Option<&Expr>) -> Option<String> {
        let name = r#as.and_then(|value| value.atom().or(value.string()))?;
        let mut parts = scope.r#as.clone();
        parts.push(name.to_owned());
        Some(parts.join("_"))
    }

    /// Route options other than `as:` and `alias:`, with the scope's, as written.
    fn options(&self, scope: &Scope, pairs: &[(&str, &Expr)]) -> Vec<String> {
        let mut options = scope.options.clone();
        options.extend(
            pairs
                .iter()
                .filter(|(key, _)| !matches!(*key, "as" | "alias"))
                .map(|(key, value)| format!("{key}: {}", value.compact())),
        );
        options
    }

    #[allow(clippy::too_many_arguments)]
    fn push(
        &mut self,
        statement: &Expr,
        target: Target,
        verb: &str,
        path: String,
        module: String,
        action: Option<String>,
        name: Option<String>,
        options: Vec<String>,
        scope: &Scope,
    ) {
        self.router.routes.push(Route {
            target,
            verb: verb.to_owned(),
            path,
            module: Some(module),
            action,
            name,
            pipelines: scope.pipes.clone(),
            live_session: scope.live_session.clone(),
            hosts: scope.hosts.clone(),
            options,
            conditions: scope.conditions.clone(),
            source: self.path.to_owned(),
            line: statement.line,
        });
    }

    /// Options given as a fourth positional argument (`get "/", Page, :home, [as: :root]`), added to `pairs`.
    fn positional_options<'e>(&self, options: Option<&&'e Expr>, pairs: &mut Vec<(&'e str, &'e Expr)>) -> bool {
        match options {
            None => true,
            Some(options) => match pairs_of(options) {
                Some(options) => {
                    pairs.extend(options);
                    true
                }
                None => false,
            },
        }
    }

    /// `get path, Controller, :action, options` and the other verbs.
    fn route(&mut self, statement: &Expr, verb: &str, args: &[Arg], scope: &Scope) {
        let (positional, mut pairs) = split(args);
        let (plug, action) = match positional.as_slice() {
            [_, plug, action] | [_, plug, action, _] => (*plug, action_text(action)),
            // The keywords are the plug's options; the route has none.
            [_, plug] if !pairs.is_empty() => (*plug, format!("[{}]", keywords(&std::mem::take(&mut pairs)))),
            _ => return self.unresolved(statement, "a route is a path, a plug and its options", scope),
        };
        if !self.positional_options(positional.get(3), &mut pairs) {
            return self.unresolved(statement, "the route's options are computed", scope);
        }
        let path = match self.path(positional.first().copied(), scope) {
            Ok(path) => path,
            Err(reason) => return self.unresolved(statement, reason, scope),
        };
        let alias = keyword_value(&pairs, "alias").and_then(Expr::bool) != Some(false);
        let module = self.module(plug, scope, alias);
        let name = self.helper(scope, keyword_value(&pairs, "as"));
        let options = self.options(scope, &pairs);
        self.push(statement, Target::Controller, verb, path, module, Some(action), name, options, scope);
    }

    /// `live path, LiveView, :action, options`.
    fn live(&mut self, statement: &Expr, args: &[Arg], scope: &Scope) {
        let (positional, mut pairs) = split(args);
        let (view, action) = match positional.as_slice() {
            [_, view] => (*view, None),
            [_, view, action] | [_, view, action, _] => (*view, Some(action_text(action))),
            _ => return self.unresolved(statement, "a live route is a path, a LiveView, an action and options", scope),
        };
        if !self.positional_options(positional.get(3), &mut pairs) {
            return self.unresolved(statement, "the route's options are computed", scope);
        }
        let path = match self.path(positional.first().copied(), scope) {
            Ok(path) => path,
            Err(reason) => return self.unresolved(statement, reason, scope),
        };
        let module = self.module(view, scope, true);
        let name = self.helper(scope, keyword_value(&pairs, "as"));
        let options = self.options(scope, &pairs);
        self.push(statement, Target::Live, "GET", path, module, action, name, options, scope);
    }

    /// `forward path, Plug, plug_options, router_options`.
    fn forward(&mut self, statement: &Expr, args: &[Arg], scope: &Scope) {
        let (positional, pairs) = split(args);
        let Some(plug) = positional.get(1) else {
            return self.unresolved(statement, "forward takes a path and a plug", scope);
        };
        let path = match self.path(positional.first().copied(), scope) {
            Ok(path) if path.split('/').any(|s| s.starts_with([':', '*'])) => {
                return self.unresolved(statement, "Phoenix forwards only static paths", scope);
            }
            Ok(path) => path,
            Err(reason) => return self.unresolved(statement, reason, scope),
        };
        // Keywords after the plug are its options, unless they are given positionally.
        let mut router_options = vec![];
        let plug_options = match positional.get(2) {
            Some(options) => {
                if !self.positional_options(positional.get(3), &mut router_options) {
                    return self.unresolved(statement, "the forward's options are computed", scope);
                }
                Some(options.compact())
            }
            None if !pairs.is_empty() => Some(keywords(&pairs)),
            None => None,
        };
        let module = self.module(plug, scope, true);
        let name = self.helper(scope, keyword_value(&router_options, "as"));
        let options = self.options(scope, &router_options);
        self.push(statement, Target::Forward, "ANY", path, module, plug_options, name, options, scope);
    }

    /// `resources path, Controller, options` and its nested routes.
    fn resources(&mut self, statement: &Expr, args: &[Arg], block: Option<&Block>, scope: &Scope) {
        let (positional, mut pairs) = split(args);
        let [path_arg, controller, rest @ ..] = positional.as_slice() else {
            return self.unresolved(statement, "resources takes a path and a controller", scope);
        };
        if !self.positional_options(rest.first(), &mut pairs) {
            return self.unresolved(statement, "the resource's options are computed", scope);
        }
        let Some(path) = path_arg.string() else {
            return self.unresolved(statement, "the path is computed", scope);
        };
        let Some(controller_name) = controller.alias() else {
            return self.unresolved(statement, "the controller is computed", scope);
        };
        let text = |key: &str| keyword_value(&pairs, key).and_then(|v| v.string().or(v.atom())).map(str::to_owned);
        let singleton = keyword_value(&pairs, "singleton").and_then(Expr::bool) == Some(true);
        let param = text("param").unwrap_or_else(|| "id".to_owned());
        let name = text("name").unwrap_or_else(|| resource_name(controller_name, "Controller"));
        let supported: Vec<&str> = ACTIONS.iter().copied().filter(|a| !singleton || *a != "index").collect();
        let actions: Vec<&str> = match (keyword_value(&pairs, "only"), keyword_value(&pairs, "except")) {
            (Some(only), _) => match only.atoms() {
                Some(only) => supported.iter().copied().filter(|a| only.iter().any(|o| o == a)).collect(),
                None => return self.unresolved(statement, "the resource's actions are computed", scope),
            },
            (None, Some(except)) => match except.atoms() {
                Some(except) => supported.iter().copied().filter(|a| !except.iter().any(|e| e == a)).collect(),
                None => return self.unresolved(statement, "the resource's actions are computed", scope),
            },
            (None, None) => supported,
        };
        let module = self.module(controller, scope, true);
        let helper = self.helper(scope, keyword_value(&pairs, "as"));
        let route_pairs: Vec<(&str, &Expr)> = pairs
            .iter()
            .filter(|(key, _)| matches!(*key, "private" | "assigns"))
            .copied()
            .collect();
        let options = self.options(scope, &route_pairs);
        let base = segments(path);
        let join = |suffix: &[&str]| {
            let mut joined = scope.path.clone();
            joined.extend(base.iter().cloned());
            joined.extend(suffix.iter().map(|s| (*s).to_owned()));
            format!("/{}", joined.join("/"))
        };
        let member = format!(":{param}");
        // A singleton's member routes are at its own path.
        let at: Vec<&str> = if singleton { vec![] } else { vec![member.as_str()] };
        let edit: Vec<&str> = at.iter().copied().chain(["edit"]).collect();
        for action in actions {
            let routes: Vec<(&str, String)> = match action {
                "index" => vec![("GET", join(&[]))],
                "edit" => vec![("GET", join(&edit))],
                "new" => vec![("GET", join(&["new"]))],
                "show" => vec![("GET", join(&at))],
                "create" => vec![("POST", join(&[]))],
                "update" => vec![("PATCH", join(&at)), ("PUT", join(&at))],
                _ => vec![("DELETE", join(&at))],
            };
            for (verb, path) in routes {
                // Phoenix names an update's PUT route nothing, so it doesn't repeat the PATCH route's helper.
                let name = if verb == "PUT" { None } else { helper.clone() };
                let (module, options) = (module.clone(), options.clone());
                self.push(statement, Target::Controller, verb, path, module, Some(atom(action)), name, options, scope);
            }
        }
        if let Some(block) = block {
            // Nested routes are in a scope at the member path, named and aliased by the resource.
            let mut inner = scope.clone();
            inner.path.extend(base);
            if !singleton {
                inner.path.push(format!(":{name}_{param}"));
            }
            inner.r#as.push(text("as").unwrap_or(name));
            if let Some(alias) = keyword_value(&pairs, "alias").and_then(Expr::alias) {
                inner.alias.push(alias.to_owned());
            }
            self.body(&block.body, &mut inner);
        }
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

/// An action as `mix phx.routes` prints it (`:index`), or its options as written.
fn action_text(expr: &Expr) -> String {
    expr.atom().map_or_else(|| expr.compact(), atom)
}

fn hosts(value: &Expr) -> Option<Vec<String>> {
    if let Some(host) = value.string() {
        return Some(vec![host.to_owned()]);
    }
    value
        .list()?
        .iter()
        .map(|item| match item {
            Arg::Positional(expr) => expr.string().map(str::to_owned),
            Arg::Pair(..) => None,
        })
        .collect()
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

#[cfg(test)]
mod tests {
    #[test]
    fn names_resources_as_phoenix_does() {
        assert_eq!(super::resource_name("ShopWeb.Admin.UserProfileController", "Controller"), "user_profile");
        assert_eq!(super::underscore("HTTPClient"), "http_client");
        assert_eq!(super::underscore("APIKey2Token"), "api_key2_token");
    }
}
