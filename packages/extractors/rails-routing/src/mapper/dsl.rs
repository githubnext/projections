//! The routing DSL a [`Mapper`] evaluates: each method by its name. [`Dsl::rails`] is Rails' own; a team's routing
//! helpers are methods of its own beside them.

use super::options::entries;
use super::{Mapper, Options};
use anyhow::Result;
use projections_extractor_ruby_support::{Call, Expr, Kind};
use std::collections::BTreeMap;
use std::rc::Rc;

/// How one DSL method evaluates a call: given the mapper, the call's expression, the call and its literal keyword
/// options (with those `with_options` blocks give it).
type Evaluate = dyn Fn(&mut Mapper<'_>, &Expr, &Call, Options) -> Result<()>;

/// One method of the routing DSL.
#[derive(Clone)]
pub struct Method {
    pub(super) evaluate: Rc<Evaluate>,
    /// Whether its positional arguments may be computed (constraint objects, a concern's or drawn file's name are read
    /// as written), rather than literal.
    pub(super) computed_arguments: bool,
    /// Whether its arguments are checked before it runs at all: `mount` checks its path when it reads it.
    pub(super) checked: bool,
    /// Whether its options are only the pairs with a literal key, others ignored (`mount App => "/path"` keys its
    /// application).
    pub(super) named: bool,
}

impl Method {
    /// A method evaluated by `evaluate`. Its positional arguments must be literal, and its options literally keyed:
    /// a call with a computed one is recorded as unresolved without calling it.
    pub fn new(evaluate: impl Fn(&mut Mapper<'_>, &Expr, &Call, Options) -> Result<()> + 'static) -> Self {
        Method {
            evaluate: Rc::new(evaluate),
            computed_arguments: false,
            checked: true,
            named: false,
        }
    }

    /// This method, taking computed positional arguments (a constraint object, say) as written.
    pub fn computed_arguments(mut self) -> Self {
        self.computed_arguments = true;
        self
    }
}

/// The routing DSL: the methods a routes file calls, by name. A call of a method it doesn't have is recorded as
/// unresolved.
#[derive(Clone, Default)]
pub struct Dsl {
    methods: BTreeMap<String, Method>,
}

/// The HTTP verb methods, each `match` with `via:` its verb.
const VERBS: [&str; 6] = ["get", "post", "put", "patch", "delete", "options"];

impl Dsl {
    /// Rails' routing DSL, as ActionDispatch's `Mapper` evaluates it.
    pub fn rails() -> Self {
        let mut dsl = Dsl::default();
        for verb in VERBS {
            let upper = verb.to_uppercase();
            dsl.define(
                verb,
                Method::new(move |m, expr, call, options| m.map_method(expr, call, options, &upper)),
            );
        }
        dsl.define("match", Method::new(|m, expr, call, options| m.match_call(expr, call, options)));
        dsl.define("root", Method::new(|m, expr, call, options| m.root(expr, call, options)));
        for (name, singleton) in [("resources", false), ("resource", true)] {
            dsl.define(
                name,
                Method::new(move |m, expr, call, options| m.resources_call(expr, call, options, singleton)),
            );
        }
        dsl.define("namespace", Method::new(|m, expr, call, options| m.namespace(expr, call, options)));
        dsl.define(
            "scope",
            Method::new(|m, expr, call, options| {
                let path: Option<Vec<String>> = call.positional().map(|p| p.name().map(str::to_owned)).collect();
                let Some(path) = path else {
                    m.unresolved(&expr.text, expr.line, "Its path is computed");
                    return Ok(());
                };
                m.scope_block(expr, &options, (!path.is_empty()).then(|| path.join("/")), Mapper::block(call))
            }),
        );
        dsl.define(
            "controller",
            Method::new(|m, expr, call, mut options| {
                if let Some(controller) = call.positional().next() {
                    options.0.push(("controller".into(), controller.clone()));
                }
                m.scope_block(expr, &options, None, Mapper::block(call))
            }),
        );
        dsl.define(
            "defaults",
            Method::new(|m, expr, call, _| {
                let mut frame = m.top().clone();
                frame
                    .defaults
                    .extend(block_value(expr, call).as_ref().map(entries).unwrap_or_default());
                // A `defaults` block adds no constraints, so it is never a constrained scope.
                let frame = m.constrained(frame, expr.line, true);
                m.within(frame, |m| m.run(Mapper::block(call)))
            })
            .computed_arguments(),
        );
        dsl.define(
            "constraints",
            Method::new(|m, expr, call, _| m.constraints_block(expr, block_value(expr, call).as_ref(), Mapper::block(call)))
                .computed_arguments(),
        );
        dsl.define(
            "shallow",
            Method::new(|m, _, call, _| {
                let mut frame = m.top().clone();
                frame.shallow = true;
                m.within(frame, |m| m.run(Mapper::block(call)))
            }),
        );
        for name in ["member", "collection", "new", "nested"] {
            // Without a block, a URL helper or a no-op that adds no routes.
            dsl.define(
                name,
                Method::new(move |m, expr, call, _| match &call.block {
                    Some(block) => m.resource_block(expr, name, &block.body),
                    None => Ok(()),
                }),
            );
        }
        dsl.define(
            "concern",
            Method::new(|m, expr, call, _| {
                match (call.positional().next().and_then(Expr::name), &call.block) {
                    (Some(concern), Some(block)) if call.positional().count() == 1 => {
                        m.concerns.insert(concern.to_owned(), block.body.clone());
                    }
                    _ => m.unresolved(&expr.text, expr.line, "A concern defined by an object, not a block, isn't expanded"),
                }
                Ok(())
            })
            .computed_arguments(),
        );
        dsl.define(
            "concerns",
            Method::new(|m, expr, call, _| {
                let names: Vec<String> = call.positional().filter_map(|p| p.names()).flatten().collect();
                m.concerns_call(expr, &names)
            }),
        );
        dsl.define(
            "mount",
            Method {
                checked: false,
                named: true,
                ..Method::new(|m, expr, call, options| m.mount(expr, call, options))
            },
        );
        dsl.define(
            "with_options",
            Method::new(|m, _, call, options| {
                let Some(block) = &call.block else { return Ok(()) };
                m.merged.push(options);
                m.aliases.extend(block.params.iter().cloned());
                let result = m.run(&block.body);
                m.aliases.truncate(m.aliases.len() - block.params.len());
                m.merged.pop();
                result
            }),
        );
        dsl.define("draw", Method::new(|m, expr, call, _| m.draw(expr, call)).computed_arguments());
        // URL helpers that add no routes.
        for name in ["direct", "resolve"] {
            dsl.define(name, Method::new(|_, _, _, _| Ok(())));
        }
        dsl
    }

    /// Defines the method `name`, replacing any it had.
    pub fn define(&mut self, name: &str, method: Method) -> &mut Self {
        self.methods.insert(name.to_owned(), method);
        self
    }

    /// Removes the method `name`, so its calls are recorded as unresolved.
    pub fn remove(&mut self, name: &str) -> &mut Self {
        self.methods.remove(name);
        self
    }

    /// The method `name`, if the DSL has it.
    pub fn get(&self, name: &str) -> Option<&Method> {
        self.methods.get(name)
    }

    /// The names of its methods, in byte order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.methods.keys().map(String::as_str)
    }
}

/// What a `defaults` or `constraints` call gives its block: its first positional argument, else its pairs as a hash.
fn block_value(expr: &Expr, call: &Call) -> Option<Expr> {
    call.positional().next().cloned().or_else(|| {
        let pairs: Vec<_> = call.pairs().map(|(k, v)| (k.clone(), v.clone())).collect();
        (!pairs.is_empty()).then(|| Expr {
            kind: Kind::Hash(pairs),
            line: expr.line,
            text: String::new(),
        })
    })
}
