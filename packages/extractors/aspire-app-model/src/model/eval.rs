//! Expressions: values, calls, and the helper methods a call runs.

use super::values::relationship;
use super::{Evaluator, MAX_DEPTH, Value};
use crate::kinds;
use crate::parse::{Arg, Body, Expr, Parameter};
use std::collections::HashMap;

impl Evaluator<'_, '_> {
    pub(super) fn eval(&mut self, expr: &Expr) -> Value {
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

    pub(super) fn call(&mut self, target: Option<&Expr>, name: &str, generics: &[String], args: &[Arg], line: usize) -> Value {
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

    pub(super) fn values(&mut self, args: &[Arg]) -> Vec<Value> {
        args.iter().map(|arg| self.eval(&arg.value)).collect()
    }

    /// The helper this file declares that a call to `name` runs: an extension method when the call has a receiver.
    pub(super) fn helper(&self, name: &str, extension: bool, args: &[Arg]) -> Option<usize> {
        self.methods.iter().position(|method| {
            let receiver = method.parameters.first().is_some_and(|p| p.receiver);
            let rest: Vec<&Parameter> = method.parameters.iter().filter(|p| !p.receiver).collect();
            let required = rest.iter().filter(|p| p.default.is_none()).count();
            method.name == name && receiver == extension && args.len() <= rest.len() && args.len() >= required
        })
    }

    pub(super) fn inline(&mut self, index: usize, receiver: Option<Value>, args: &[Arg], values: Vec<Value>, line: usize) -> Value {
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
}
