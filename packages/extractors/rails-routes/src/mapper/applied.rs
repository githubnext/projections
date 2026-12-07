//! Which of the constraints in effect constrain a route, as `ActionDispatch::Routing::Mapper::Mapping` splits them: a
//! key naming one of the route's segments is that segment's requirement, a key naming an attribute of the request
//! (`subdomain`, `host`, `format`) is a condition on the request, a constraint object or lambda checks the request, and
//! Rails drops any other key. So a scope's requirement for `:id` reaches only the routes with an `:id` segment.

use super::Scope;
use crate::scope::{Constraint, Frame};
use regex::Regex;
use std::rc::Rc;
use std::sync::LazyLock;

static SEGMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[:*]([A-Za-z_][A-Za-z0-9_]*)").unwrap());

/// Request attributes a route's conditions can match: the public methods of `ActionDispatch::Request` that Rails keeps
/// as conditions (`Mapping#build_conditions`) and that a routes file might name.
const REQUEST: &[&str] = &[
    "subdomain",
    "subdomains",
    "domain",
    "host",
    "hostname",
    "host_with_port",
    "raw_host_with_port",
    "port",
    "port_string",
    "standard_port",
    "optional_port",
    "server_name",
    "server_port",
    "protocol",
    "scheme",
    "ssl?",
    "local?",
    "xhr?",
    "xml_http_request?",
    "format",
    "formats",
    "variant",
    "accepts",
    "accept",
    "accept_charset",
    "accept_encoding",
    "accept_language",
    "ip",
    "remote_ip",
    "method",
    "request_method",
    "request_method_symbol",
    "method_symbol",
    "get?",
    "post?",
    "put?",
    "patch?",
    "delete?",
    "head?",
    "path",
    "path_info",
    "fullpath",
    "original_fullpath",
    "script_name",
    "url",
    "original_url",
    "base_url",
    "query_string",
    "user_agent",
    "referer",
    "referrer",
    "authorization",
    "content_type",
    "content_mime_type",
    "media_type",
    "content_length",
    "content_charset",
    "server_software",
    "from",
    "headers",
    "request_id",
    "uuid",
];

#[derive(PartialEq)]
enum Role {
    /// The requirement of one of the route's segments.
    Segment,
    /// A condition on the request, or a constraint object that checks it.
    Request,
    /// Neither: Rails drops it for this route.
    Unused,
}

fn role(constraint: &Constraint, segments: &[String]) -> Role {
    match constraint.key.as_deref() {
        None => Role::Request,
        // A segment the path names, `:format` included, before any request attribute of the same name.
        Some(key) if segments.iter().any(|segment| segment == key) => Role::Segment,
        // Rails keeps a `controller` requirement for every route; `format` is the request's, whether its optional
        // `(.:format)` suffix or its `Accept` header gives it.
        Some(key) if key == "controller" || key == "format" || REQUEST.contains(&key) => Role::Request,
        Some(_) => Role::Unused,
    }
}

/// The last entry for each key, at its place: a later declaration overrides an earlier one, as Rails merges them.
fn latest<'a>(constraints: &[&'a Constraint]) -> Vec<&'a Constraint> {
    constraints
        .iter()
        .enumerate()
        .filter(|(index, constraint)| constraint.key.is_none() || !constraints[index + 1..].iter().any(|later| later.key == constraint.key))
        .map(|(_, constraint)| *constraint)
        .collect()
}

pub struct Applied {
    /// Every constraint Rails applies to the route, from its scopes, its resource and its own options.
    pub constraints: Vec<String>,
    /// Those it lists: its segments' requirements, wherever they're declared, then the request constraints it or its
    /// resource declares.
    pub listed: Vec<String>,
    /// The innermost constrained scope it's declared in that gives it a request constraint.
    pub scope: Option<Rc<Scope>>,
}

/// The constraints that apply to a route at `path` declared in `frame` with its own `declared` constraints.
pub fn applied(frame: &Frame, declared: &[Constraint], path: &str) -> Applied {
    let mut segments: Vec<String> = Vec::new();
    for capture in SEGMENT.captures_iter(path) {
        if !segments.iter().any(|segment| segment == &capture[1]) {
            segments.push(capture[1].to_owned());
        }
    }
    let all = latest(&frame.constraints.iter().chain(declared).collect::<Vec<_>>());
    // Each segment's requirement in path order, wherever it's declared: moving it between declarations changes nothing,
    // and a block's requirement for a segment the route lacks never reaches it.
    let requirements: Vec<String> = segments
        .iter()
        .filter_map(|segment| {
            all.iter()
                .find(|constraint| constraint.key.as_deref() == Some(segment) && role(constraint, &segments) == Role::Segment)
                .map(|constraint| constraint.text.clone())
        })
        .collect();
    // The request constraints in effect, all of them or only those it or its resource declares: one a block overrides
    // is no longer its own.
    let request = |own: bool| -> Vec<String> {
        all.iter()
            .filter(|constraint| (!own || constraint.own) && role(constraint, &segments) == Role::Request)
            .map(|constraint| constraint.text.clone())
            .collect()
    };
    // A block's request constraints are its scope's; a block with none for this route isn't its scope, so constraining
    // the block's other segments, or moving the route out of it, leaves the route as it was.
    let mut scope = frame.scope.clone();
    while let Some(current) = &scope {
        if current
            .constraints
            .iter()
            .any(|constraint| role(constraint, &segments) == Role::Request)
        {
            break;
        }
        scope = current.parent.clone();
    }
    Applied {
        constraints: requirements.iter().cloned().chain(request(false)).collect(),
        listed: requirements.into_iter().chain(request(true)).collect(),
        scope,
    }
}
