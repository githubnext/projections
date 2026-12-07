//! What the calls chained on a resource say about it: relationships, endpoints, images and the rest.

use super::values::{argument, integer, is_true, relationship, string};
use super::{Evaluator, Value};
use crate::kinds;
use crate::parse::{Arg, Expr};
use serde_json::{Map, Value as Json, json};

impl Evaluator<'_, '_> {
    pub(super) fn on_resource(
        &mut self,
        resource: &str,
        name: &str,
        generics: &[String],
        args: &[Arg],
        values: &[Value],
        line: usize,
    ) -> Value {
        let same = Value::Resource(resource.to_owned());
        if let Some(kind) = relationship(name) {
            let at =
                argument(args, if kind == "references" { "source" } else { "dependency" }, 0).or_else(|| argument(args, "resource", 0));
            let connection = argument(args, "connectionName", usize::MAX).and_then(|at| string(&values[at]));
            let via = |endpoint: Option<&str>| match (endpoint, &connection) {
                (Some(endpoint), _) => format!("{name}(endpoint {endpoint})"),
                (None, Some(connection)) => format!("{name}(connectionName {connection})"),
                (None, None) => name.to_owned(),
            };
            if !at.is_some_and(|at| self.link(kind, resource, &values[at], via)) {
                let written = at.map_or_else(String::new, |at| args[at].text.clone());
                self.unresolved(line, format!("{name}({written}): the argument isn't a resource this file declares"));
            }
            return same;
        }
        match name {
            "WithEnvironment" if args.len() >= 2 => {
                // `name` and its value (a string, an endpoint, a parameter, a resource) in either order.
                let name_at = argument(args, "name", 0);
                let value_at = (0..args.len()).find(|at| Some(*at) != name_at);
                let variable = name_at.map_or_else(String::new, |at| string(&values[at]).unwrap_or_else(|| args[at].text.clone()));
                let linked =
                    value_at.is_some_and(|at| self.link("references", resource, &values[at], |_| format!("WithEnvironment({variable})")));
                if !linked {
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
                    let image = data.get("image").and_then(Json::as_str).map(untagged);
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
                    let label = arg
                        .name
                        .as_ref()
                        .map_or_else(|| name.to_owned(), |label| format!("{name}({label})"));
                    self.link("references", resource, value, |_| label.clone());
                }
                same
            }
            _ => Value::Part(resource.to_owned(), None),
        }
    }

    pub(super) fn endpoint(&mut self, resource: &str, method: &str, args: &[Arg], values: &[Value]) {
        // `WithEndpoint("http", e => …)` changes an endpoint another call declared.
        if args.iter().any(|arg| matches!(arg.value, Expr::Lambda { .. })) {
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

    pub(super) fn data(&mut self, resource: &str) -> &mut Map<String, Json> {
        &mut self
            .app
            .resources
            .get_mut(resource)
            .expect("a resource value names a declared resource")
            .data
    }

    pub(super) fn call_made(&mut self, resource: &str, method: &str) {
        if let Some(resource) = self.app.resources.get_mut(resource)
            && !resource.calls.iter().any(|call| call == method)
        {
            resource.calls.push(method.to_owned());
        }
    }
}

/// An image reference without its tag: a `:` after the last `/`, so a registry's port (`localhost:5000/api`) stays.
fn untagged(image: &str) -> String {
    let name = image.rfind('/').map_or(0, |slash| slash + 1);
    match image[name..].rfind(':') {
        Some(colon) => image[..name + colon].to_owned(),
        None => image.to_owned(),
    }
}
