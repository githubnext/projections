//! The router DSL an [`Evaluator`] evaluates: each macro by its name. [`Dsl::phoenix`] is `Phoenix.Router`'s own; a
//! team's routing macros are macros of its own beside them.

use super::{Evaluator, Scope, loops};
use projections_extractor_elixir_support::{Arg, Block, Expr};
use std::collections::BTreeMap;
use std::rc::Rc;

/// One use of a macro in a router: the statement, the macro's name, its arguments and its `do` block.
pub struct Invocation<'s> {
    pub statement: &'s Expr,
    pub name: &'s str,
    pub args: &'s [Arg],
    pub block: Option<&'s Block>,
}

/// How a macro evaluates an invocation, in the scope it is in (which a `pipe_through` adds to).
type Evaluate = dyn Fn(&mut Evaluator<'_>, &Invocation<'_>, &mut Scope);

/// One macro of the router DSL.
#[derive(Clone)]
pub struct Macro {
    pub(super) evaluate: Rc<Evaluate>,
}

impl Macro {
    /// A macro evaluated by `evaluate`.
    pub fn new(evaluate: impl Fn(&mut Evaluator<'_>, &Invocation<'_>, &mut Scope) + 'static) -> Self {
        Macro {
            evaluate: Rc::new(evaluate),
        }
    }
}

/// The router DSL: the macros a router calls, by name. One it doesn't have is another library's macro
/// ([`Evaluator::unknown`]).
#[derive(Clone, Default)]
pub struct Dsl {
    macros: BTreeMap<String, Macro>,
}

/// The HTTP verb macros.
const VERBS: [&str; 9] = ["get", "post", "put", "patch", "delete", "options", "connect", "trace", "head"];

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

impl Dsl {
    /// `Phoenix.Router`'s DSL, as it builds the routes.
    pub fn phoenix() -> Self {
        let mut dsl = Dsl::default();
        dsl.define(
            "pipeline",
            Macro::new(|e, call, scope| e.pipeline(call.statement, call.args, call.block, scope)),
        );
        dsl.define(
            "pipe_through",
            Macro::new(|e, call, scope| match call.args {
                [Arg::Positional(pipes)] => match super::pipelines(pipes) {
                    Some(pipes) => scope.pipes.extend(pipes),
                    None => e.unresolved(call.statement, "the pipelines are computed", scope),
                },
                _ => e.unresolved(call.statement, "pipe_through takes one pipeline or a list of them", scope),
            }),
        );
        dsl.define(
            "scope",
            Macro::new(|e, call, scope| e.scope(call.statement, call.args, call.block, scope)),
        );
        dsl.define(
            "live_session",
            Macro::new(|e, call, scope| e.live_session(call.statement, call.args, call.block, scope)),
        );
        dsl.define(
            "resources",
            Macro::new(|e, call, scope| e.resources(call.statement, call.args, call.block, scope)),
        );
        dsl.define("live", Macro::new(|e, call, scope| e.live(call.statement, call.args, scope)));
        dsl.define("forward", Macro::new(|e, call, scope| e.forward(call.statement, call.args, scope)));
        dsl.define(
            "match",
            Macro::new(|e, call, scope| match call.args.first() {
                Some(Arg::Positional(verb)) => match verb.atom() {
                    Some(atom) => {
                        let verb = if atom == "*" { "ANY".to_owned() } else { atom.to_uppercase() };
                        e.route(call.statement, &verb, &call.args[1..], scope);
                    }
                    None => e.unresolved(call.statement, "the verb is computed", scope),
                },
                _ => e.unresolved(call.statement, "match takes a verb, a path, a plug and its options", scope),
            }),
        );
        for verb in VERBS {
            let upper = verb.to_uppercase();
            dsl.define(
                verb,
                Macro::new(move |e, call, scope| e.route(call.statement, &upper, call.args, scope)),
            );
        }
        for name in ["if", "unless"] {
            dsl.define(
                name,
                Macro::new(|e, call, scope| e.condition(call.statement, call.name, call.args, call.block, scope)),
            );
        }
        dsl.define(
            "for",
            Macro::new(|e, call, scope| match (call.block, loops::literal_loop(call.args)) {
                (Some(block), Some((variable, values))) => {
                    for value in values {
                        let mut inner = scope.clone();
                        inner.bindings.push((variable.clone(), value));
                        e.body(&block.body, &mut inner);
                    }
                }
                // A loop over computed values is another macro's block, as Phoenix's router doesn't know it either.
                _ => e.unknown(call, scope),
            }),
        );
        dsl.define(
            "plug",
            Macro::new(|e, call, scope| e.unresolved(call.statement, "a plug outside a pipeline", scope)),
        );
        for name in QUIET {
            dsl.define(name, Macro::new(|_, _, _| {}));
        }
        dsl
    }

    /// Defines the macro `name`, replacing any it had.
    pub fn define(&mut self, name: &str, r#macro: Macro) -> &mut Self {
        self.macros.insert(name.to_owned(), r#macro);
        self
    }

    /// Removes the macro `name`, so its uses are another library's macro's.
    pub fn remove(&mut self, name: &str) -> &mut Self {
        self.macros.remove(name);
        self
    }

    /// The macro `name`, if the DSL has it.
    pub fn get(&self, name: &str) -> Option<&Macro> {
        self.macros.get(name)
    }

    /// The names of its macros, in byte order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.macros.keys().map(String::as_str)
    }
}
