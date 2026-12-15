//! `scope` and `live_session`: the state they give the routes inside them.

use super::{Evaluator, LiveSession, Scope, pairs_of, positional_atom, segments, split};
use projections_extractor_elixir_support::{Arg, Block, Expr};

impl Evaluator<'_> {
    /// `scope "/path", Alias, options do … end`: its block, evaluated in the scope it opens.
    pub fn scope(&mut self, statement: &Expr, args: &[Arg], block: Option<&Block>, outer: &Scope) {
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
            [first] if outer.text(first).is_none() => Some(*first),
            [first, rest @ ..] if outer.text(first).is_some() && rest.len() <= 2 => {
                path = outer.text(first);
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
                "path" => match outer.text(value) {
                    Some(value) => path = Some(value),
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

    /// `live_session :name, options do … end`: its block's LiveView routes, in the session.
    pub fn live_session(&mut self, statement: &Expr, args: &[Arg], block: Option<&Block>, outer: &Scope) {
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
