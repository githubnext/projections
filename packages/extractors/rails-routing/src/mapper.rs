//! Evaluates a routes file's DSL as ActionDispatch's `Mapper` does, without
//! running Ruby: each call adds routes or scopes the calls in its block. What
//! can't be known without running the application (methods from gems, computed
//! arguments, loops) is recorded as unresolved, never guessed.

mod applied;
mod dsl;
mod matching;
mod mount;
mod options;
mod resources;

pub use dsl::{Dsl, Method};
pub use options::Options;

use crate::scope::{Constraint, Format, Frame, join_name, join_path};
use anyhow::Result;
use options::{constraints, entries, literal_arguments, pair_text, requirement};
use projections_extractor_ruby_support::{Arg, Call, Expr, Kind, Stmt, inflect::Inflections, parse};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    /// HTTP verbs, or `ANY` for `via: :all` and mounts.
    pub verbs: Vec<String>,
    /// The path pattern without its format suffix.
    pub path: String,
    /// The pattern as Rails prints it, with `(.:format)` when the route has one.
    pub pattern: String,
    pub controller: Option<String>,
    pub action: Option<String>,
    /// A non-controller endpoint as written: `redirect("/new")`, a Rack app, a mounted engine.
    pub endpoint: Option<String>,
    pub name: Option<String>,
    /// Every constraint Rails applies to it, from its scopes, its resource and its own options: those whose key is one of
    /// its path's segments or an attribute of the request, and constraint objects. Keys for segments it lacks are dropped,
    /// as Rails drops them.
    pub constraints: Vec<String>,
    /// The constraints it lists: its segments' requirements, wherever they're declared, then the request constraints
    /// it or its resource declares. A block's request constraints are its scope's (`scope`).
    pub listed_constraints: Vec<String>,
    pub defaults: Vec<String>,
    pub conditions: Vec<String>,
    pub mount: bool,
    pub source: String,
    pub line: usize,
    /// The innermost `scope`, `namespace`, `controller` or `constraints` block it's declared in that gives it a request
    /// constraint (`subdomain: "api"`, a constraint object).
    pub scope: Option<Rc<Scope>>,
}

/// A `scope`, `namespace`, `controller` or `constraints` block that gives every route inside it constraints, recorded
/// once rather than as a change of each route.
#[derive(Clone, Debug, PartialEq)]
pub struct Scope {
    /// Its place among the application's constrained scopes, in the order they're declared.
    pub index: usize,
    pub path: String,
    /// What tells a `constraints` block from other constrained blocks at its path: the keys it constrains, or a
    /// constraint object as written up to its arguments. A `scope`, `namespace` or `controller` block has none: its path
    /// identifies it, and its constraints are options it may gain or lose.
    pub identity: Option<String>,
    /// The constraints it adds to those of the scope it is in (`parent`).
    pub constraints: Vec<Constraint>,
    pub parent: Option<Rc<Scope>>,
    pub source: String,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Unresolved {
    pub text: String,
    pub reason: String,
    pub source: String,
    pub line: usize,
    pub conditions: Vec<String>,
}

/// Loads `config/routes/<name>.rb` for `draw(name)`: its path and statements, if it exists.
pub type Loader<'a> = dyn Fn(&str) -> Result<Option<(String, Vec<Stmt>)>> + 'a;

/// Evaluates a routes file's statements with a routing DSL ([`Dsl`]): what a DSL method's [`Method`] works with.
pub struct Mapper<'a> {
    stack: Vec<Frame>,
    pub routes: Vec<Route>,
    pub unresolved: Vec<Unresolved>,
    names: BTreeSet<String>,
    concerns: BTreeMap<String, Vec<Stmt>>,
    inflections: &'a Inflections,
    api_only: bool,
    source: String,
    load: &'a Loader<'a>,
    dsl: &'a Dsl,
    drawing: Vec<String>,
    /// Options `with_options` blocks give every call inside them, innermost last.
    merged: Vec<Options>,
    /// `with_options` block parameters, whose calls are the mapper's own.
    aliases: Vec<String>,
    /// The constrained scopes, in the order they're declared.
    pub scopes: Vec<Rc<Scope>>,
}

impl<'a> Mapper<'a> {
    pub fn new(source: &str, inflections: &'a Inflections, api_only: bool, load: &'a Loader<'a>, dsl: &'a Dsl) -> Self {
        Mapper {
            stack: vec![Frame::default()],
            routes: vec![],
            unresolved: vec![],
            names: BTreeSet::new(),
            concerns: BTreeMap::new(),
            inflections,
            api_only,
            source: source.to_owned(),
            load,
            dsl,
            drawing: vec![],
            merged: vec![],
            aliases: vec![],
            scopes: vec![],
        }
    }

    /// `frame`, a block's scope declared at `line`, as a constrained scope when it adds constraints: they are the
    /// scope's, not the routes' own. A `constraints` block (`keyed`) is identified by what it constrains.
    fn constrained(&mut self, mut frame: Frame, line: usize, keyed: bool) -> Frame {
        let parent = self.top();
        if frame.constraints.len() > parent.constraints.len() {
            for constraint in &mut frame.constraints[parent.constraints.len()..] {
                constraint.own = false;
            }
            let scope = Rc::new(Scope {
                index: self.scopes.len(),
                // Directly in a resource's block, its routes' paths start with the resource's.
                path: match frame.resource.as_ref().filter(|_| frame.resource_scope()) {
                    Some(resource) => join_path(&frame.path, &resource.collection_scope()),
                    None => crate::scope::normalize_path(&frame.path),
                },
                identity: crate::scope::identity(&frame.constraints[parent.constraints.len()..], keyed),
                constraints: frame.constraints[parent.constraints.len()..].to_vec(),
                parent: parent.scope.clone(),
                source: self.source.clone(),
                line,
            });
            self.scopes.push(scope.clone());
            frame.scope = Some(scope);
        }
        frame
    }

    fn top(&self) -> &Frame {
        self.stack.last().expect("the root frame stays")
    }

    /// Runs `body` with `frame` as the innermost scope.
    fn within(&mut self, frame: Frame, body: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        self.stack.push(frame);
        let result = body(self);
        self.stack.pop();
        result
    }

    /// Records `text`, declared at `line` of the file being read, as a declaration whose routes aren't expanded, for
    /// `reason`, under the conditions in effect.
    pub fn unresolved(&mut self, text: &str, line: usize, reason: &str) {
        let conditions = self.top().conditions.clone();
        self.unresolved.push(Unresolved {
            text: text.to_owned(),
            reason: reason.to_owned(),
            source: self.source.clone(),
            line,
            conditions,
        });
    }

    /// Evaluates the statements of a `draw` block or a routing block.
    pub fn run(&mut self, statements: &[Stmt]) -> Result<()> {
        for statement in statements {
            match statement {
                Stmt::Expr(expr) => match expr.call() {
                    Some(call) if call.receiver.as_ref().is_none_or(|r| self.aliases.contains(&r.text)) => self.evaluate(expr, call)?,
                    _ => self.unresolved(&expr.text, expr.line, "Ruby the routes reader doesn't evaluate"),
                },
                Stmt::If {
                    condition,
                    negated,
                    then,
                    otherwise,
                    ..
                } => {
                    let (holds, fails) = if *negated { ("unless", "if") } else { ("if", "unless") };
                    for (keyword, branch) in [(holds, then), (fails, otherwise)] {
                        let mut frame = self.top().clone();
                        frame.conditions.push(format!("{keyword} {condition}"));
                        self.within(frame, |mapper| mapper.run(branch))?;
                    }
                }
                Stmt::Other { line, text } => self.unresolved(text, *line, "Ruby the routes reader doesn't evaluate"),
            }
        }
        Ok(())
    }

    fn block(call: &Call) -> &[Stmt] {
        call.block.as_ref().map_or(&[], |b| b.body.as_slice())
    }

    /// Evaluates `call`, the call `expr` makes, as the DSL's method of its name does: a method the DSL lacks is recorded
    /// as unresolved, and so is a call whose arguments or options are computed where the method needs them literal.
    pub fn evaluate(&mut self, expr: &Expr, call: &Call) -> Result<()> {
        let name = call.name.as_str();
        let Some(method) = self.dsl.get(name).cloned() else {
            let reason = format!("`{name}` isn't part of Rails' routing DSL (it may come from a gem), so its routes aren't expanded");
            self.unresolved(&expr.text, expr.line, &reason);
            return Ok(());
        };
        if method.checked && !literal_arguments(call, method.computed_arguments) {
            self.unresolved(
                &expr.text,
                expr.line,
                "Its arguments are computed, so its routes aren't known without running the application",
            );
            return Ok(());
        }
        let options = if method.named {
            Some(Options::named(call))
        } else {
            Options::of(call)
        };
        let Some(mut options) = options else {
            self.unresolved(&expr.text, expr.line, "Its options are computed");
            return Ok(());
        };
        // `with_options`: the call's own options win over the block's.
        for merged in self.merged.iter().rev() {
            for (key, value) in &merged.0 {
                if !options.has(key) {
                    options.0.push((key.clone(), value.clone()));
                }
            }
        }
        (method.evaluate)(self, expr, call, options)
    }

    /// `scope(path, options) { body }` declared by `expr`: `body` evaluated in the scope `options` and `path` open, a
    /// constrained scope when they add constraints.
    pub fn scope_block(&mut self, expr: &Expr, options: &Options, path: Option<String>, body: &[Stmt]) -> Result<()> {
        let frame = self.scope(options, path);
        let frame = self.constrained(frame, expr.line, false);
        self.within(frame, |m| m.run(body))
    }

    /// `constraints(value) { body }` declared by `expr`: `body` evaluated under the requirements or request constraints
    /// `value` gives (a hash of them, or a constraint object or lambda, recorded as written), a constrained scope
    /// identified by what it constrains.
    pub fn constraints_block(&mut self, expr: &Expr, value: Option<&Expr>, body: &[Stmt]) -> Result<()> {
        let mut frame = self.top().clone();
        frame.constraints.extend(value.map(constraints).unwrap_or_default());
        let frame = self.constrained(frame, expr.line, true);
        self.within(frame, |m| m.run(body))
    }

    /// Evaluates `ruby`, routing DSL that `expr` stands for, in the scope in effect, as if it were written at `expr`'s
    /// line of the file being read: every statement it holds, however many lines it spans, gives that line as its
    /// evidence. How a house helper says which Rails routes it draws.
    pub fn expand(&mut self, expr: &Expr, ruby: &str) -> Result<()> {
        let mut statements = parse(ruby, &self.source)?;
        for statement in &mut statements {
            at_line(statement, expr.line);
        }
        self.run(&statements)
    }

    fn concerns_call(&mut self, expr: &Expr, names: &[String]) -> Result<()> {
        for name in names {
            match self.concerns.get(name).cloned() {
                Some(body) => self.run(&body)?,
                None => self.unresolved(&expr.text, expr.line, &format!("No concern named `{name}` is declared before it")),
            }
        }
        Ok(())
    }

    fn draw(&mut self, expr: &Expr, call: &Call) -> Result<()> {
        let Some(name) = call
            .positional()
            .next()
            .and_then(Expr::name)
            .filter(|n| !self.drawing.contains(&n.to_string()))
        else {
            self.unresolved(&expr.text, expr.line, "The routes file it draws isn't named literally");
            return Ok(());
        };
        let Some((path, statements)) = (self.load)(name)? else {
            self.unresolved(&expr.text, expr.line, &format!("config/routes/{name}.rb doesn't exist"));
            return Ok(());
        };
        let outer = std::mem::replace(&mut self.source, path);
        self.drawing.push(name.to_owned());
        let result = self.run(&statements);
        self.drawing.pop();
        self.source = outer;
        result
    }

    fn namespace(&mut self, expr: &Expr, call: &Call, options: Options) -> Result<()> {
        let Some(path) = call.positional().next().and_then(Expr::name).map(str::to_owned) else {
            self.unresolved(&expr.text, expr.line, "Its name is computed");
            return Ok(());
        };
        let mut options = options;
        let as_ = options.name("as").unwrap_or_else(|| path.clone());
        let path_option = options
            .take("path")
            .and_then(|p| p.name().map(str::to_owned))
            .unwrap_or_else(|| path.clone());
        let mut frame = self.top().clone();
        frame.path = join_path(&frame.path, &path_option);
        let module = options.name("module").unwrap_or_else(|| path.clone());
        let mut scoped = options.without(&["as", "module"]);
        scoped.0.extend([
            ("module".into(), literal(&module)),
            ("as".into(), literal(&as_)),
            ("shallow_path".into(), literal(&path_option)),
            ("shallow_prefix".into(), literal(&as_)),
        ]);
        self.within(frame, |m| {
            let frame = m.scope(&scoped, None);
            let frame = m.constrained(frame, expr.line, false);
            m.within(frame, |m| m.run(Self::block(call)))
        })
    }

    /// The frame `scope(path, options)` opens: `Mapper#scope`'s merges.
    fn scope(&self, options: &Options, path: Option<String>) -> Frame {
        let parent = self.top();
        let mut frame = parent.clone();
        let nested = parent.level == crate::scope::Level::Nested;
        let path = path.or_else(|| options.name("path"));
        if let Some(path) = &path {
            frame.path = join_path(&parent.path, path);
        }
        let as_ = options.name("as");
        let shallow_path = options.name("shallow_path").or_else(|| path.clone().filter(|_| !nested));
        let shallow_prefix = options.name("shallow_prefix").or_else(|| as_.clone().filter(|_| !nested));
        if let Some(child) = shallow_path {
            frame.shallow_path = Some(join_path(parent.shallow_path.as_deref().unwrap_or(""), &child));
        }
        if let Some(child) = shallow_prefix {
            frame.shallow_prefix = Some(join_name(parent.shallow_prefix.as_deref(), &child));
        }
        if let Some(child) = as_ {
            frame.as_ = Some(join_name(parent.as_.as_deref(), &child));
        }
        if let Some(child) = options.name("module") {
            frame.module = Some(match &parent.module {
                Some(module) => format!("{module}/{child}"),
                None => child,
            });
        }
        for (key, target) in [("controller", &mut frame.controller), ("action", &mut frame.action)] {
            if let Some(value) = options.name(key) {
                *target = Some(value);
            }
        }
        if let Some(value) = options.get("constraints") {
            frame.constraints.extend(constraints(value));
        }
        if let Some(defaults) = options.get("defaults") {
            frame.defaults.extend(entries(defaults));
        }
        if options.has("shallow") {
            frame.shallow = options.truthy("shallow");
        }
        if options.has("only") || options.has("except") {
            frame.only = options.names("only");
            frame.except = options.names("except");
        }
        if let Some(via) = options.names("via") {
            frame.via = Some(via);
        }
        if let Some(format) = options.get("format") {
            frame.format = Some(format_of(format));
        }
        for (key, value) in &options.without(SCOPE_OPTIONS).0 {
            match value.kind {
                Kind::Regex(_) => frame.constraints.push(requirement(key, value)),
                _ => frame.defaults.push(pair_text(key, value)),
            }
        }
        frame
    }
}

/// Places `statement`, and everything in it, at `line`.
fn at_line(statement: &mut Stmt, line: usize) {
    match statement {
        Stmt::Expr(expr) => expr_at_line(expr, line),
        Stmt::If {
            line: at, then, otherwise, ..
        } => {
            *at = line;
            for inner in then.iter_mut().chain(otherwise.iter_mut()) {
                at_line(inner, line);
            }
        }
        Stmt::Other { line: at, .. } => *at = line,
    }
}

/// Places `expr`, and everything in it, at `line`.
fn expr_at_line(expr: &mut Expr, line: usize) {
    expr.line = line;
    match &mut expr.kind {
        Kind::Array(items) => items.iter_mut().for_each(|item| expr_at_line(item, line)),
        Kind::Hash(pairs) => pairs.iter_mut().for_each(|(key, value)| {
            expr_at_line(key, line);
            expr_at_line(value, line);
        }),
        Kind::Lambda(block) => block.body.iter_mut().for_each(|inner| at_line(inner, line)),
        Kind::Call(call) => {
            if let Some(receiver) = &mut call.receiver {
                expr_at_line(receiver, line);
            }
            for arg in &mut call.args {
                match arg {
                    Arg::Positional(value) | Arg::Splat(value) => expr_at_line(value, line),
                    Arg::Pair(key, value) => {
                        expr_at_line(key, line);
                        expr_at_line(value, line);
                    }
                }
            }
            if let Some(block) = &mut call.block {
                block.body.iter_mut().for_each(|inner| at_line(inner, line));
            }
        }
        _ => {}
    }
}

/// The options `scope` reads itself; others become requirements or defaults.
const SCOPE_OPTIONS: &[&str] = &[
    "path",
    "as",
    "module",
    "controller",
    "action",
    "constraints",
    "defaults",
    "shallow",
    "shallow_path",
    "shallow_prefix",
    "only",
    "except",
    "via",
    "format",
    "path_names",
];

fn format_of(value: &Expr) -> Format {
    match value.kind {
        Kind::Bool(true) => Format::Required,
        Kind::Bool(false) => Format::Off,
        _ => Format::Optional,
    }
}

fn literal(text: &str) -> Expr {
    Expr {
        kind: Kind::Str {
            value: text.to_owned(),
            interpolated: false,
        },
        line: 0,
        text: format!("{text:?}"),
    }
}
