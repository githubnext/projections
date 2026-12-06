//! Evaluates an AppHost's source as far as it can be read without running it:
//! the builder `DistributedApplication.CreateBuilder` returns, the resources
//! each `Add*` call on it (or on another resource) adds, the variables that
//! hold them, and what each chained call says about a resource. Helper
//! methods declared in the same file are followed with their arguments bound.
//! Whatever needs the program to run (a name computed at run time, a
//! resource a helper in another file returns) is recorded as unresolved.

use crate::kinds;
use crate::lexer::Token;
use crate::parse::{self, Arg, Body, Expr, Item, Method, Parameter};
use serde_json::{Map, Value as Json, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// An AppHost: the directory of its project (or file-based app) and what its source declares.
#[derive(Debug, Default)]
pub(crate) struct AppHost {
    pub directory: String,
    pub label: String,
    /// Its project file, when it has one (a file-based AppHost has none).
    pub project: Option<String>,
    pub files: Vec<String>,
    /// The projects its `Projects.*` types name: the class name to the project file's path.
    pub projects: BTreeMap<String, String>,
    pub resources: BTreeMap<String, Resource>,
    pub edges: BTreeMap<(String, String, String), Edge>,
    pub unresolved: Vec<Unresolved>,
}

#[derive(Debug)]
pub(crate) struct Resource {
    pub name: String,
    pub kind: &'static str,
    pub data: Map<String, Json>,
    pub endpoints: BTreeMap<String, Map<String, Json>>,
    pub calls: Vec<String>,
    pub conditional: bool,
    pub file: String,
    pub line: usize,
}

#[derive(Debug)]
pub(crate) struct Edge {
    /// The calls that make it, with what they name (`WithEnvironment(API_URL)`).
    pub via: BTreeSet<String>,
    pub conditional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Unresolved {
    pub file: String,
    pub line: usize,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Builder,
    Resource(String),
    /// Something of a resource: an endpoint (named when constant), its connection string, a property.
    Part(String, Option<String>),
    Str(String),
    Unknown,
}

/// Nested helper calls followed at most.
const MAX_DEPTH: usize = 16;

/// Reads one source file of `app`.
pub(crate) fn evaluate(app: &mut AppHost, file: &str, source: &str) {
    let tokens = crate::lexer::lex(source);
    let items = parse::items(&tokens);
    let mut methods = Vec::new();
    collect_methods(&items, &mut methods);
    let mut evaluator = Evaluator {
        app,
        file,
        methods: &methods,
        globals: HashMap::new(),
        frames: Vec::new(),
        conditional: 0,
    };
    evaluator.items(&items);
}

/// Whether a source file declares an AppHost: it calls `DistributedApplication.CreateBuilder`.
pub(crate) fn declares_app_host(source: &str) -> bool {
    if !source.contains("CreateBuilder") {
        return false;
    }
    let tokens = crate::lexer::lex(source);
    tokens
        .windows(3)
        .any(|window| window[0].keyword("DistributedApplication") && window[1].is(".") && window[2].keyword("CreateBuilder"))
}

fn collect_methods<'a>(items: &'a [Item], methods: &mut Vec<Method<'a>>) {
    for item in items {
        match item {
            Item::Statement(tokens) => {
                if let Some(method) = parse::method(tokens, None) {
                    methods.push(method);
                }
            }
            Item::Block { head, body } => {
                if let Some(method) = parse::method(head, Some(body)) {
                    methods.push(method);
                }
                collect_methods(body, methods);
            }
        }
    }
}

struct Evaluator<'a, 'm> {
    app: &'a mut AppHost,
    file: &'a str,
    methods: &'a [Method<'m>],
    globals: HashMap<String, Value>,
    /// The locals of each helper being followed, innermost last.
    frames: Vec<HashMap<String, Value>>,
    /// How many conditions or loops enclose what is being read.
    conditional: usize,
}

const CONDITIONS: [&str; 7] = ["if", "else", "while", "for", "foreach", "switch", "catch"];

impl Evaluator<'_, '_> {
    /// Reads statements in order; a `return` ends them with its value.
    fn items(&mut self, items: &[Item]) -> Option<Value> {
        for item in items {
            match item {
                Item::Statement(tokens) => {
                    if parse::method(tokens, None).is_some() {
                        continue;
                    }
                    if let Some(value) = self.statement(tokens) {
                        return Some(value);
                    }
                }
                Item::Block { head, body } => {
                    if let Some(method) = parse::method(head, Some(body)) {
                        // An entry point runs; any other method runs only when called.
                        if method.name == "Main" && self.frames.is_empty() {
                            self.items(body);
                        }
                        continue;
                    }
                    let conditional = head.first().is_some_and(|t| CONDITIONS.iter().any(|word| t.keyword(word)))
                        || head.iter().any(|t| t.keyword("case") || t.keyword("default"));
                    // `x = y switch {`, a `using (var x = …)` block and the like read their head too.
                    if head.first().is_some_and(|t| t.keyword("using")) {
                        self.statement(head);
                    }
                    self.conditional += usize::from(conditional);
                    let returned = self.items(body);
                    self.conditional -= usize::from(conditional);
                    if returned.is_some() && !self.frames.is_empty() {
                        return returned;
                    }
                }
            }
        }
        None
    }

    fn statement(&mut self, tokens: &[Token]) -> Option<Value> {
        let mut tokens = tokens;
        let mut conditional = false;
        loop {
            let first = tokens.first()?;
            if ["if", "while", "for", "foreach", "using", "lock", "fixed"]
                .iter()
                .any(|word| first.keyword(word))
                && tokens.get(1).is_some_and(|t| t.is("("))
            {
                let close = parse::closing(tokens, 1)?;
                conditional |= !first.keyword("using") && !first.keyword("lock") && !first.keyword("fixed");
                tokens = &tokens[close + 1..];
            } else if first.keyword("else") {
                conditional = true;
                tokens = &tokens[1..];
            } else if [
                "using",
                "do",
                "try",
                "finally",
                "unsafe",
                "const",
                "static",
                "readonly",
                "private",
                "public",
                "internal",
                "protected",
            ]
            .iter()
            .any(|word| first.keyword(word))
            {
                tokens = &tokens[1..];
            } else {
                break;
            }
        }
        self.conditional += usize::from(conditional);
        let result = self.simple_statement(tokens);
        self.conditional -= usize::from(conditional);
        result
    }

    fn simple_statement(&mut self, tokens: &[Token]) -> Option<Value> {
        let first = tokens.first()?;
        if first.keyword("return") {
            return Some(self.eval(&parse::expression(&tokens[1..])));
        }
        if ["yield", "throw", "break", "continue", "goto", "case", "default"]
            .iter()
            .any(|word| first.keyword(word))
        {
            return None;
        }
        match parse::find(tokens, "=") {
            Some(equals) => {
                let value = self.eval(&parse::expression(&tokens[equals + 1..]));
                let target = &tokens[..equals];
                let name = target.last().and_then(Token::ident);
                let member = target.len() > 1 && (target[target.len() - 2].is(".") || target[target.len() - 2].is("?."));
                if let Some(name) = name
                    && !member
                {
                    self.bind(name, value);
                }
            }
            None => {
                self.eval(&parse::expression(tokens));
            }
        }
        None
    }

    fn bind(&mut self, name: &str, value: Value) {
        match self.frames.last_mut() {
            Some(frame) => frame.insert(name.to_owned(), value),
            None => self.globals.insert(name.to_owned(), value),
        };
    }

    fn lookup(&self, name: &str) -> Value {
        self.frames
            .last()
            .and_then(|frame| frame.get(name))
            .or_else(|| self.globals.get(name))
            .cloned()
            .unwrap_or(Value::Unknown)
    }

    fn eval(&mut self, expr: &Expr) -> Value {
        match expr {
            Expr::Str(Some(text)) => Value::Str(text.clone()),
            Expr::Str(None) | Expr::Lambda | Expr::Other(_) => Value::Unknown,
            Expr::Name(name) => self.lookup(name),
            Expr::Member { target, name } => match self.eval(target) {
                Value::Resource(resource) if name == "Resource" => Value::Resource(resource),
                Value::Resource(resource) | Value::Part(resource, _) => Value::Part(resource, None),
                _ => Value::Unknown,
            },
            Expr::Concat(parts) => {
                let values: Vec<Value> = parts.iter().map(|part| self.eval(part)).collect();
                let mut joined = String::new();
                for value in values {
                    match value {
                        Value::Str(text) => joined.push_str(&text),
                        _ => return Value::Unknown,
                    }
                }
                Value::Str(joined)
            }
            Expr::Either(options) => {
                self.conditional += 1;
                let values: Vec<Value> = options.iter().map(|option| self.eval(option)).collect();
                self.conditional -= 1;
                let first = values.first().cloned().unwrap_or(Value::Unknown);
                if values.iter().all(|value| *value == first) {
                    first
                } else {
                    Value::Unknown
                }
            }
            Expr::Call {
                target,
                name,
                generics,
                args,
                line,
            } => self.call(target.as_deref(), name, generics, args, *line),
        }
    }

    fn call(&mut self, target: Option<&Expr>, name: &str, generics: &[String], args: &[Arg], line: usize) -> Value {
        let Some(target) = target else {
            let values = self.values(args);
            return match self.helper(name, false, args) {
                Some(method) => self.inline(method, None, args, values, line),
                None => Value::Unknown,
            };
        };
        if matches!(target, Expr::Name(n) if n == "DistributedApplication") && name == "CreateBuilder" {
            self.values(args);
            return Value::Builder;
        }
        let receiver = self.eval(target);
        let values = self.values(args);
        if matches!(receiver, Value::Builder | Value::Resource(_))
            && let Some(method) = self.helper(name, true, args)
        {
            return self.inline(method, Some(receiver), args, values, line);
        }
        match receiver {
            Value::Builder if kinds::adds(name) && !args.is_empty() => self.add(None, name, generics, args, &values, line),
            Value::Resource(resource) => self.on_resource(&resource, name, generics, args, &values, line),
            Value::Builder | Value::Str(_) => Value::Unknown,
            Value::Part(..) | Value::Unknown => {
                if relationship(name).is_some() {
                    let receiver = match target {
                        Expr::Name(variable) => format!("`{variable}`"),
                        _ => "its receiver".to_owned(),
                    };
                    self.unresolved(line, format!("{name}: {receiver} isn't a resource this file declares"));
                }
                Value::Unknown
            }
        }
    }

    fn values(&mut self, args: &[Arg]) -> Vec<Value> {
        args.iter().map(|arg| self.eval(&arg.value)).collect()
    }

    /// The helper this file declares that a call to `name` runs: an extension method when the call has a receiver.
    fn helper(&self, name: &str, extension: bool, args: &[Arg]) -> Option<usize> {
        self.methods.iter().position(|method| {
            let receiver = method.parameters.first().is_some_and(|p| p.receiver);
            let rest: Vec<&Parameter> = method.parameters.iter().filter(|p| !p.receiver).collect();
            let required = rest.iter().filter(|p| p.default.is_none()).count();
            method.name == name && receiver == extension && args.len() <= rest.len() && args.len() >= required
        })
    }

    fn inline(&mut self, index: usize, receiver: Option<Value>, args: &[Arg], values: Vec<Value>, line: usize) -> Value {
        let methods = self.methods;
        let method = &methods[index];
        if self.frames.len() >= MAX_DEPTH {
            self.unresolved(line, format!("{}: helper calls nest more than {MAX_DEPTH} deep", method.name));
            return Value::Unknown;
        }
        let mut frame = HashMap::new();
        let mut parameters = method.parameters.iter();
        if let Some(receiver) = &receiver
            && let Some(parameter) = parameters.next()
        {
            frame.insert(parameter.name.clone(), receiver.clone());
        }
        let rest: Vec<&Parameter> = parameters.collect();
        let mut position = 0;
        for (arg, value) in args.iter().zip(values) {
            let parameter = match &arg.name {
                Some(name) => rest.iter().find(|p| &p.name == name),
                None => {
                    position += 1;
                    rest.get(position - 1)
                }
            };
            if let Some(parameter) = parameter {
                frame.insert(parameter.name.clone(), value);
            }
        }
        for parameter in &rest {
            if !frame.contains_key(&parameter.name) {
                let value = parameter.default.as_ref().map_or(Value::Unknown, |default| self.eval(default));
                frame.insert(parameter.name.clone(), value);
            }
        }
        self.frames.push(frame);
        let result = match &method.body {
            Body::Block(items) => self.items(items),
            Body::Expression(expr) => Some(self.eval(expr)),
        };
        self.frames.pop();
        match result {
            Some(value) => value,
            None if method.returns_void => Value::Unknown,
            None => receiver.unwrap_or(Value::Unknown),
        }
    }

    /// The resource an `Add*` call adds, as a child of `parent` when it is called on one.
    fn add(&mut self, parent: Option<&str>, method: &str, generics: &[String], args: &[Arg], values: &[Value], line: usize) -> Value {
        let Some(at) = argument(args, "name", 0) else {
            return Value::Unknown;
        };
        let name = match &values[at] {
            Value::Str(name) => name.clone(),
            _ => {
                self.unresolved(
                    line,
                    format!("{method}: the resource's name `{}` isn't a constant string", args[at].text),
                );
                return Value::Unknown;
            }
        };
        let conditional = self.conditional > 0;
        if let Some(existing) = self.app.resources.get_mut(&name) {
            existing.conditional &= conditional;
        } else {
            let kind = kinds::kind(method);
            let mut data = Map::new();
            data.insert("method".into(), json!(method));
            self.describe(&mut data, kind, method, generics, args, values, at);
            self.app.resources.insert(
                name.clone(),
                Resource {
                    name: name.clone(),
                    kind,
                    data,
                    endpoints: BTreeMap::new(),
                    calls: Vec::new(),
                    conditional,
                    file: self.file.to_owned(),
                    line,
                },
            );
        }
        if let Some(parent) = parent {
            self.edge("parent", &name, parent, method.to_owned());
        }
        // Resources passed to it, such as a server's password parameter.
        for (index, (arg, value)) in args.iter().zip(values).enumerate() {
            if index == at {
                continue;
            }
            if let Some((target, _)) = target(value) {
                let label = arg.name.clone().unwrap_or_else(|| format!("argument {}", index + 1));
                self.edge("references", &name, &target, format!("{method}({label})"));
            }
        }
        Value::Resource(name)
    }

    /// What an `Add*` call's arguments say about the resource it adds.
    #[allow(clippy::too_many_arguments)]
    fn describe(
        &self,
        data: &mut Map<String, Json>,
        kind: &str,
        method: &str,
        generics: &[String],
        args: &[Arg],
        values: &[Value],
        name_at: usize,
    ) {
        let constant = |name: &str, position: usize| -> Option<String> {
            argument(args, name, position).and_then(|at| match &values[at] {
                Value::Str(text) => Some(text.clone()),
                _ => None,
            })
        };
        match (kind, method) {
            ("project", _) => {
                if let Some(type_name) = generics.first() {
                    let class = type_name.strip_prefix("global::").unwrap_or(type_name);
                    match self.app.projects.get(class.strip_prefix("Projects.").unwrap_or(class)) {
                        Some(path) => data.insert("project".into(), json!(path)),
                        None => data.insert("projectType".into(), json!(class)),
                    };
                } else if let Some(path) = constant("projectPath", 1).or_else(|| constant("path", 1)) {
                    data.insert("project".into(), json!(self.path(&path)));
                }
            }
            (_, "AddContainer") => {
                if let Some(image) = constant("image", 1) {
                    let tag = constant("tag", 2);
                    data.insert(
                        "image".into(),
                        json!(match tag {
                            Some(tag) => format!("{image}:{tag}"),
                            None => image,
                        }),
                    );
                }
            }
            (_, "AddDockerfile") => {
                if let Some(context) = constant("contextPath", 1) {
                    data.insert("build".into(), json!(self.path(&context)));
                }
                if let Some(dockerfile) = constant("dockerfilePath", 2) {
                    data.insert("dockerfile".into(), json!(dockerfile));
                }
            }
            (_, "AddExecutable") => {
                if let Some(command) = constant("command", 1) {
                    data.insert("command".into(), json!(command));
                }
                if let Some(directory) = constant("workingDirectory", 2) {
                    data.insert("workingDirectory".into(), json!(self.path(&directory)));
                }
            }
            ("parameter", _) => {
                let secret = argument(args, "secret", usize::MAX)
                    .map(|at| &args[at])
                    .or_else(|| (args.len() == 2 && args[1].name.is_none()).then(|| &args[1]))
                    .is_some_and(|arg| is_true(&arg.value));
                if secret {
                    data.insert("secret".into(), json!(true));
                }
            }
            // A connection string's value, like a parameter's, is never read.
            ("connection-string", _) => {}
            _ => {
                let arguments: Vec<String> = args
                    .iter()
                    .zip(values)
                    .enumerate()
                    .filter(|(index, _)| *index != name_at)
                    .filter_map(|(_, (arg, value))| match value {
                        Value::Str(text) => Some(match &arg.name {
                            Some(name) => format!("{name}: {text}"),
                            None => text.clone(),
                        }),
                        _ => None,
                    })
                    .collect();
                if !arguments.is_empty() {
                    data.insert("arguments".into(), json!(arguments));
                }
            }
        }
    }

    fn on_resource(&mut self, resource: &str, name: &str, generics: &[String], args: &[Arg], values: &[Value], line: usize) -> Value {
        let same = Value::Resource(resource.to_owned());
        if let Some(kind) = relationship(name) {
            let at =
                argument(args, if kind == "references" { "source" } else { "dependency" }, 0).or_else(|| argument(args, "resource", 0));
            match at.and_then(|at| target(&values[at])) {
                Some((target, endpoint)) => {
                    let mut via = name.to_owned();
                    if let Some(endpoint) = endpoint {
                        via = format!("{name}(endpoint {endpoint})");
                    } else if let Some(connection) = argument(args, "connectionName", usize::MAX).and_then(|at| string(&values[at])) {
                        via = format!("{name}(connectionName {connection})");
                    }
                    self.edge(kind, resource, &target, via);
                }
                None => {
                    let written = at.map_or_else(String::new, |at| args[at].text.clone());
                    self.unresolved(line, format!("{name}({written}): the argument isn't a resource this file declares"));
                }
            }
            return same;
        }
        match name {
            "WithEnvironment" if args.len() >= 2 => {
                if let Some((target, _)) = target(&values[1]) {
                    let variable = string(&values[0]).unwrap_or_else(|| args[0].text.clone());
                    self.edge("references", resource, &target, format!("WithEnvironment({variable})"));
                } else {
                    self.call_made(resource, name);
                }
                same
            }
            "WithExternalHttpEndpoints" => {
                self.data(resource).insert("external".into(), json!(true));
                same
            }
            "WithHttpEndpoint" | "WithHttpsEndpoint" | "WithEndpoint" => {
                self.endpoint(resource, name, args, values);
                same
            }
            "WithImage" => {
                if let Some(image) = argument(args, "image", 0).and_then(|at| string(&values[at])) {
                    let tag = argument(args, "tag", 1).and_then(|at| string(&values[at]));
                    let image = tag.map_or(image.clone(), |tag| format!("{image}:{tag}"));
                    self.data(resource).insert("image".into(), json!(image));
                }
                same
            }
            "WithImageTag" => {
                if let Some(tag) = argument(args, "tag", 0).and_then(|at| string(&values[at])) {
                    let data = self.data(resource);
                    let image = data
                        .get("image")
                        .and_then(Json::as_str)
                        .map(|image| image.split(':').next().unwrap_or(image).to_owned());
                    match image {
                        Some(image) => data.insert("image".into(), json!(format!("{image}:{tag}"))),
                        None => data.insert("imageTag".into(), json!(tag)),
                    };
                }
                same
            }
            "WithImageRegistry" => {
                if let Some(registry) = argument(args, "registry", 0).and_then(|at| string(&values[at])) {
                    self.data(resource).insert("registry".into(), json!(registry));
                }
                same
            }
            "WithReplicas" => {
                if let Some(replicas) = argument(args, "replicas", 0).and_then(|at| integer(&args[at])) {
                    self.data(resource).insert("replicas".into(), json!(replicas));
                }
                same
            }
            "GetEndpoint" => Value::Part(resource.to_owned(), argument(args, "name", 0).and_then(|at| string(&values[at]))),
            _ if kinds::adds(name) && !args.is_empty() => self.add(Some(resource), name, generics, args, values, line),
            _ if kinds::configures(name) => {
                self.call_made(resource, name);
                for (arg, value) in args.iter().zip(values) {
                    if let Some((target, _)) = target(value) {
                        let label = arg
                            .name
                            .as_ref()
                            .map_or_else(|| name.to_owned(), |label| format!("{name}({label})"));
                        self.edge("references", resource, &target, label);
                    }
                }
                same
            }
            _ => Value::Part(resource.to_owned(), None),
        }
    }

    fn endpoint(&mut self, resource: &str, method: &str, args: &[Arg], values: &[Value]) {
        // `WithEndpoint("http", e => …)` changes an endpoint another call declared.
        if args.iter().any(|arg| matches!(arg.value, Expr::Lambda)) {
            self.call_made(resource, method);
            return;
        }
        let scheme = match method {
            "WithHttpEndpoint" => Some("http".to_owned()),
            "WithHttpsEndpoint" => Some("https".to_owned()),
            _ => argument(args, "scheme", 2).and_then(|at| string(&values[at])),
        };
        let name_at = if method == "WithEndpoint" { 3 } else { 2 };
        let name = argument(args, "name", name_at)
            .and_then(|at| string(&values[at]))
            .or_else(|| scheme.clone());
        let Some(name) = name else {
            self.call_made(resource, method);
            return;
        };
        let mut endpoint = Map::new();
        if let Some(scheme) = scheme {
            endpoint.insert("scheme".into(), json!(scheme));
        }
        for (key, position) in [("port", 0), ("targetPort", 1)] {
            if let Some(port) = argument(args, key, position).and_then(|at| integer(&args[at])) {
                endpoint.insert(key.into(), json!(port));
            }
        }
        let external_at = if method == "WithEndpoint" { 6 } else { usize::MAX };
        if argument(args, "isExternal", external_at).is_some_and(|at| is_true(&args[at].value)) {
            endpoint.insert("external".into(), json!(true));
        }
        if let Some(resource) = self.app.resources.get_mut(resource) {
            resource.endpoints.insert(name, endpoint);
        }
    }

    fn data(&mut self, resource: &str) -> &mut Map<String, Json> {
        &mut self
            .app
            .resources
            .get_mut(resource)
            .expect("a resource value names a declared resource")
            .data
    }

    fn call_made(&mut self, resource: &str, method: &str) {
        if let Some(resource) = self.app.resources.get_mut(resource)
            && !resource.calls.iter().any(|call| call == method)
        {
            resource.calls.push(method.to_owned());
        }
    }

    fn edge(&mut self, kind: &str, from: &str, to: &str, via: String) {
        if from == to {
            return;
        }
        let conditional = self.conditional > 0;
        let edge = self
            .app
            .edges
            .entry((kind.to_owned(), from.to_owned(), to.to_owned()))
            .or_insert_with(|| Edge {
                via: BTreeSet::new(),
                conditional,
            });
        edge.via.insert(via);
        edge.conditional &= conditional;
    }

    fn unresolved(&mut self, line: usize, message: String) {
        self.app.unresolved.push(Unresolved {
            file: self.file.to_owned(),
            line,
            message,
        });
    }

    /// A path an AppHost names, relative to its directory, as a repository path.
    fn path(&self, path: &str) -> String {
        join(&self.app.directory, path)
    }
}

/// The relationship a call makes from the resource it is called on.
fn relationship(method: &str) -> Option<&'static str> {
    match method {
        "WithReference" => Some("references"),
        "WaitFor" | "WaitForStart" | "WaitForCompletion" => Some("waits-for"),
        "WithParentRelationship" => Some("parent"),
        _ => None,
    }
}

/// The resource a value is, or is part of, and the endpoint it names.
fn target(value: &Value) -> Option<(String, Option<String>)> {
    match value {
        Value::Resource(resource) => Some((resource.clone(), None)),
        Value::Part(resource, endpoint) => Some((resource.clone(), endpoint.clone())),
        _ => None,
    }
}

fn string(value: &Value) -> Option<String> {
    match value {
        Value::Str(text) => Some(text.clone()),
        _ => None,
    }
}

fn integer(arg: &Arg) -> Option<i64> {
    match &arg.value {
        Expr::Other(text) => text.replace('_', "").parse().ok(),
        _ => None,
    }
}

/// The index of the argument for parameter `name`: named, else the `position`th positional one.
fn argument(args: &[Arg], name: &str, position: usize) -> Option<usize> {
    if let Some(at) = args.iter().position(|arg| arg.name.as_deref() == Some(name)) {
        return Some(at);
    }
    let positional: Vec<usize> = args
        .iter()
        .enumerate()
        .filter(|(_, arg)| arg.name.is_none())
        .map(|(at, _)| at)
        .collect();
    positional.get(position).copied()
}

/// `path`, as a project file or AppHost names it, relative to the repository directory `directory`, normalized.
/// MSBuild separates a path's segments with `\` or `/` on every operating system.
pub(crate) fn join(directory: &str, path: &str) -> String {
    let rooted = path.starts_with(['/', '\\']);
    let mut parts: Vec<&str> = if rooted || directory == "." {
        Vec::new()
    } else {
        directory.split('/').collect()
    };
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    // Outside the repository: as written.
                    return path.to_owned();
                }
            }
            other => parts.push(other),
        }
    }
    if parts.is_empty() { ".".to_owned() } else { parts.join("/") }
}

fn is_true(expr: &Expr) -> bool {
    matches!(expr, Expr::Name(name) if name == "true")
}
