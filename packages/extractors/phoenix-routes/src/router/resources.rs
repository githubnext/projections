//! `resources`: each action's routes in Phoenix's order, and nested routes at the member path.

use super::{ACTIONS, Evaluator, Scope, Target, atom, keyword_value, resource_name, segments, split};
use projections_extractor_elixir_support::{Arg, Block, Expr};

impl Evaluator<'_> {
    /// `resources path, Controller, options` and its nested routes.
    pub(super) fn resources(&mut self, statement: &Expr, args: &[Arg], block: Option<&Block>, scope: &Scope) {
        let (positional, mut pairs) = split(args);
        let [path_arg, controller, rest @ ..] = positional.as_slice() else {
            return self.unresolved(statement, "resources takes a path and a controller", scope);
        };
        if !self.positional_options(rest.first(), &mut pairs) {
            return self.unresolved(statement, "the resource's options are computed", scope);
        }
        let Some(path) = scope.text(path_arg) else {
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
        let Some(module) = self.module(controller, scope, true) else {
            return self.unresolved(statement, "the controller is computed", scope);
        };
        let helper = self.helper(scope, keyword_value(&pairs, "as"));
        let route_pairs: Vec<(&str, &Expr)> = pairs
            .iter()
            .filter(|(key, _)| matches!(*key, "private" | "assigns"))
            .copied()
            .collect();
        let options = self.options(scope, &route_pairs);
        let base = segments(&path);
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
                self.push(
                    statement,
                    Target::Controller,
                    verb,
                    path,
                    module,
                    Some(atom(action)),
                    name,
                    options,
                    scope,
                );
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
            // The member scope takes the resource's `alias:` (`false` resets it) and its private and assigns.
            match keyword_value(&pairs, "alias") {
                Some(alias) if alias.bool() == Some(false) => inner.alias.clear(),
                Some(alias) => inner.alias.extend(alias.alias().map(str::to_owned)),
                None => {}
            }
            inner
                .options
                .extend(route_pairs.iter().map(|(key, value)| format!("{key}: {}", value.compact())));
            self.body(&block.body, &mut inner);
        }
    }
}
