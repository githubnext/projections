//! Routes to controllers, LiveViews and forwarded plugs, joined with their scope.

use super::{Evaluator, Route, Scope, Target, atom, keyword_value, keywords, pairs_of, segments, split};
use projections_extractor_elixir_support::{Arg, Expr};

impl Evaluator<'_> {
    /// A route's path joined with its scope's, or why it can't be.
    pub(super) fn path(&self, expr: Option<&Expr>, scope: &Scope) -> Result<String, &'static str> {
        let Some(expr) = expr else {
            return Err("the path is missing");
        };
        let Some(path) = scope.text(expr) else {
            return Err("the path is computed");
        };
        let mut joined = scope.path.clone();
        joined.extend(segments(&path));
        Ok(format!("/{}", joined.join("/")))
    }

    /// A plug or controller module joined with its scope's alias (an Erlang module's atom as written), or `None`
    /// when it is computed (`@controller`, a variable).
    pub(super) fn module(&self, expr: &Expr, scope: &Scope, alias: bool) -> Option<String> {
        match (expr.alias(), expr.atom()) {
            (Some(module), _) if alias && !scope.alias.is_empty() => Some(format!("{}.{module}", scope.alias.join("."))),
            (Some(module), _) => Some(module.to_owned()),
            (None, Some(_)) => Some(expr.compact()),
            (None, None) => None,
        }
    }

    pub(super) fn helper(&self, scope: &Scope, r#as: Option<&Expr>) -> Option<String> {
        let name = r#as.and_then(|value| value.atom().or(value.string()))?;
        let mut parts = scope.r#as.clone();
        parts.push(name.to_owned());
        Some(parts.join("_"))
    }

    /// Route options other than `as:` and `alias:`, with the scope's, as written.
    pub(super) fn options(&self, scope: &Scope, pairs: &[(&str, &Expr)]) -> Vec<String> {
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
    pub(super) fn push(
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
    pub(super) fn positional_options<'e>(&self, options: Option<&&'e Expr>, pairs: &mut Vec<(&'e str, &'e Expr)>) -> bool {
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
    pub(super) fn route(&mut self, statement: &Expr, verb: &str, args: &[Arg], scope: &Scope) {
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
        let Some(module) = self.module(plug, scope, alias) else {
            return self.unresolved(statement, "the plug is computed", scope);
        };
        let name = self.helper(scope, keyword_value(&pairs, "as"));
        let options = self.options(scope, &pairs);
        self.push(
            statement,
            Target::Controller,
            verb,
            path,
            module,
            Some(action),
            name,
            options,
            scope,
        );
    }

    /// `live path, LiveView, :action, options`.
    pub(super) fn live(&mut self, statement: &Expr, args: &[Arg], scope: &Scope) {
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
        let Some(module) = self.module(view, scope, true) else {
            return self.unresolved(statement, "the LiveView is computed", scope);
        };
        let name = self.helper(scope, keyword_value(&pairs, "as"));
        let options = self.options(scope, &pairs);
        self.push(statement, Target::Live, "GET", path, module, action, name, options, scope);
    }

    /// `forward path, Plug, plug_options, router_options`.
    pub(super) fn forward(&mut self, statement: &Expr, args: &[Arg], scope: &Scope) {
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
                // With the plug's options given positionally, trailing keywords are the router's options.
                router_options.extend(pairs.iter().copied());
                Some(options.compact())
            }
            None if !pairs.is_empty() => Some(keywords(&pairs)),
            None => None,
        };
        let Some(module) = self.module(plug, scope, true) else {
            return self.unresolved(statement, "the plug is computed", scope);
        };
        let name = self.helper(scope, keyword_value(&router_options, "as"));
        let options = self.options(scope, &router_options);
        self.push(statement, Target::Forward, "ANY", path, module, plug_options, name, options, scope);
    }
}

/// An action as `mix phx.routes` prints it (`:index`), or its options as written.
pub(super) fn action_text(expr: &Expr) -> String {
    expr.atom().map_or_else(|| expr.compact(), atom)
}
