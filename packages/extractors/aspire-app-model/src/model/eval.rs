//! Expressions: values, calls, and the helper methods a call runs.

use super::objects::member;
use super::values::relationship;
use super::{Evaluator, Frame, MAX_DEPTH, NULL, Value, merge};
use crate::kinds;
use crate::parse::{Arg, Body, Expr, Parameter};

impl Evaluator<'_, '_> {
    pub(super) fn eval(&mut self, expr: &Expr) -> Value {
        match expr {
            Expr::Str(Some(text)) => Value::Str(text.clone()),
            Expr::Str(None) => Value::Unknown,
            Expr::Other(text) => {
                self.unread(text);
                Value::Unknown
            }
            // A lambda that isn't an argument may run later, or not: what it adds is conditional.
            Expr::Lambda { parameters, body } => {
                self.lambda(parameters, body, &[], true);
                Value::Unknown
            }
            Expr::Switch { subject, arms } => self.switch(subject, arms),
            Expr::Tested { test, value } => {
                self.eval(test);
                self.eval(value)
            }
            Expr::Index { target, key } => self.index(target, key),
            Expr::Name(name) => match self.find(name) {
                Some(value) => value,
                // The literal: `null` can't name a variable, and `@null`, which can, is found above without its `@`.
                None if name == NULL => Value::Null,
                None => self.constant(expr),
            },
            Expr::Member { target, name } => match self.eval(target) {
                Value::Unknown => self.enum_member(target, name).unwrap_or_else(|| self.constant(expr)),
                value => match self.property(&value, name) {
                    Some(found) => found,
                    None => member(value, name),
                },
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
                merge(values)
            }
            Expr::Call {
                target,
                name,
                generics,
                args,
                line,
            } => self.call(target.as_deref(), name, generics, args, *line),
            Expr::New { type_name, args, members } => {
                let values = self.values(args);
                let properties = type_name
                    .as_ref()
                    .and_then(|name| self.records.get(name))
                    .cloned()
                    .unwrap_or_default();
                let mut object: Vec<(Option<String>, Value)> = args
                    .iter()
                    .zip(values)
                    .enumerate()
                    .map(|(index, (arg, value))| (arg.name.clone().or_else(|| properties.get(index).cloned()), value))
                    .collect();
                for (name, expr) in members {
                    let value = self.eval(expr);
                    object.push((name.clone(), value));
                }
                Value::Object(object)
            }
        }
    }

    /// A call: its receiver, then the call itself under the conditional compilation branches enclosing its line, so
    /// `.WithReference(cache)` between `#if` and `#endif` in a chain is conditional, and what it is called on isn't.
    pub(super) fn call(&mut self, target: Option<&Expr>, name: &str, generics: &[String], args: &[Arg], line: usize) -> Value {
        let generics = &self.types(generics);
        // `this.Method()` calls the same instance's method, as `Method()` does.
        let target = target.filter(|target| !matches!(target, Expr::Name(name) if name == "this"));
        let Some(target) = target else {
            let entered = self.enter(line);
            let values = self.values(args);
            let value = match self.helper(name, false, args) {
                Some(method) => self.inline(method, None, args, values, generics, line),
                None => Value::Unknown,
            };
            self.leave(entered);
            return value;
        };
        if name == "CreateBuilder" && distributed_application(target) {
            self.values(args);
            return Value::Builder;
        }
        if let Some(members) = self.enum_values(target, name, generics) {
            return members;
        }
        let receiver = self.eval(target);
        let entered = self.enter(line);
        if let Some(value) = self.collection_call(&receiver, name, args) {
            self.leave(entered);
            return value;
        }
        let values = self.values(args);
        let call = Call {
            target,
            name,
            generics,
            args,
            line,
        };
        let value = self.dispatch(receiver, &call, &values);
        self.leave(entered);
        value
    }

    /// A call on `receiver`: a helper the file declares, an integration method, or each of the resources a condition
    /// chooses between.
    ///
    /// Null receivers: a call on `null` is made on nothing, so it adds, relates and leaves unresolved nothing, and a
    /// receiver that may be `null` (a helper that returns it under a condition) is called on its other alternatives
    /// only. That is what `?.` does, and `.` reads the same way (see `parse::member_access`): on `null` it would throw
    /// rather than make the call. So `connector?.WithParentRelationship(group)` draws the parent edge, conditionally,
    /// and lists nothing unresolved.
    fn dispatch(&mut self, receiver: Value, call: &Call<'_>, values: &[Value]) -> Value {
        let Call {
            target,
            name,
            generics,
            args,
            line,
        } = *call;
        if matches!(receiver, Value::Builder | Value::Resource(_))
            && let Some(method) = self.helper(name, true, args)
        {
            return self.inline(method, Some(receiver), args, values.to_vec(), generics, line);
        }
        match receiver {
            Value::Builder if kinds::adds(name) && !args.is_empty() => self.add(None, name, generics, args, values, line),
            Value::Resource(resource) => self.on_resource(&resource, name, generics, args, values, line),
            Value::Either(options) => {
                self.conditional += 1;
                let results = options.into_iter().map(|option| self.dispatch(option, call, values)).collect();
                self.conditional -= 1;
                merge(results)
            }
            Value::Builder => {
                // Not an integration's `Add*` method, nor a helper this project declares: one a package or another
                // project declares, whatever it adds unseen.
                if !kinds::adds(name) && name != "Build" {
                    self.unresolved(
                        line,
                        format!("{name}: not a helper the AppHost's project declares, so what it adds isn't drawn"),
                    );
                }
                Value::Unknown
            }
            Value::Null => Value::Null,
            Value::Str(_) | Value::Object(_) | Value::Enum(..) => Value::Unknown,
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

    /// The `const` field a name not bound here names (`WebApi`, `Services.WebApi`): one the file's classes declare or
    /// import with `using static`, or one any class of the AppHost's or its referenced projects' source declares.
    fn constant(&self, expr: &Expr) -> Value {
        let constants = &self.app.constants;
        let found = match expr {
            Expr::Name(name) => constants.simple(name, self.file, self.imports.get(self.file).map_or(&[], Vec::as_slice)),
            // A variable, even one whose value is unknown, hides a type of its name.
            _ => crate::constants::dotted(expr)
                .filter(|path| path.starts_with("global::") || path.split('.').next().is_none_or(|root| self.find(root).is_none()))
                .and_then(|path| constants.qualified(&path)),
        };
        found.map_or(Value::Unknown, Value::Str)
    }

    /// The values of a call's arguments. A lambda among them is run once, conditionally, with its parameters unknown:
    /// the call may run it, later or never, and what it adds is still drawn.
    pub(super) fn values(&mut self, args: &[Arg]) -> Vec<Value> {
        args.iter().map(|arg| self.eval(&arg.value)).collect()
    }

    /// The helper a call to `name` runs: an extension method when the call has a receiver. One the file being read
    /// declares, else one another file of the AppHost's project does.
    pub(super) fn helper(&self, name: &str, extension: bool, args: &[Arg]) -> Option<usize> {
        let matches = |method: &&crate::parse::Method| {
            let receiver = method.parameters.first().is_some_and(|p| p.receiver);
            let rest: Vec<&Parameter> = method.parameters.iter().filter(|p| !p.receiver).collect();
            let required = rest.iter().filter(|p| p.default.is_none()).count();
            !method.property && method.name == name && receiver == extension && args.len() <= rest.len() && args.len() >= required
        };
        let found = |own: bool| {
            self.methods
                .iter()
                .position(|method| (method.file == self.file) == own && matches(&method) && (own || !method.local))
        };
        found(true).or_else(|| found(false))
    }

    pub(super) fn inline(
        &mut self,
        index: usize,
        receiver: Option<Value>,
        args: &[Arg],
        values: Vec<Value>,
        generics: &[String],
        line: usize,
    ) -> Value {
        let methods = self.methods;
        let method = &methods[index];
        if self.frames.len() >= MAX_DEPTH {
            self.unresolved(line, format!("{}: helper calls nest more than {MAX_DEPTH} deep", method.name));
            return Value::Unknown;
        }
        let mut frame = Frame {
            closure: method.local,
            entry: self.conditional,
            compiled: self.compiled,
            types: method.generics.iter().cloned().zip(generics.iter().cloned()).collect(),
            ..Frame::default()
        };
        let mut parameters = method.parameters.iter();
        if let Some(receiver) = &receiver
            && let Some(parameter) = parameters.next()
        {
            frame.locals.insert(parameter.name.clone(), receiver.clone());
        }
        let rest: Vec<&Parameter> = parameters.collect();
        // A helper in another file reads its defaults and body there: its constants, not the caller's variables.
        let caller = std::mem::replace(&mut self.file, method.file);
        // An unnamed argument is its position's parameter, as C# binds it: named ones before it are in position.
        for (index, (arg, value)) in args.iter().zip(values).enumerate() {
            let parameter = match &arg.name {
                Some(name) => rest.iter().find(|p| &p.name == name),
                None => rest.get(index),
            };
            if let Some(parameter) = parameter {
                frame.locals.insert(parameter.name.clone(), value);
            }
        }
        for parameter in &rest {
            if !frame.locals.contains_key(&parameter.name) {
                let value = parameter.default.as_ref().map_or(Value::Unknown, |default| self.eval(default));
                frame.locals.insert(parameter.name.clone(), value);
            }
        }
        self.frames.push(frame);
        let line = self.line;
        let result = match &method.body {
            Body::Block(items) => self.items(items),
            Body::Expression(expr) => Some(self.eval(expr)),
        };
        self.line = line;
        self.file = caller;
        let frame = self.frames.pop().unwrap_or_default();
        self.conditional -= frame.diverged;
        let mut returns = frame.returns;
        returns.extend(result);
        match returns.is_empty() {
            false if !method.tuple.is_empty() => super::catalogs::named(merge(returns), &method.tuple),
            false => merge(returns),
            true if method.returns_void => Value::Unknown,
            true => receiver.unwrap_or(Value::Unknown),
        }
    }
}

/// A call as written: what it is called on, its name, generic arguments, arguments and line.
#[derive(Clone, Copy)]
struct Call<'c> {
    target: &'c Expr,
    name: &'c str,
    generics: &'c [String],
    args: &'c [Arg],
    line: usize,
}

/// Whether `expr` names `DistributedApplication`, qualified (`Aspire.Hosting.DistributedApplication`) or not.
fn distributed_application(expr: &Expr) -> bool {
    match expr {
        Expr::Name(name) | Expr::Member { name, .. } => name.trim_start_matches("global::") == "DistributedApplication",
        _ => false,
    }
}
