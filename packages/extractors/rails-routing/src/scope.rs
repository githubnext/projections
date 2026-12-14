//! The routing scope: what each `scope`, `namespace`, resource and member
//! block contributes to the routes inside it, as ActionDispatch's
//! `Mapper::Scope` merges it.

use crate::mapper::Scope;
use crate::resource::Resource;
use regex::Regex;
use std::rc::Rc;
use std::sync::LazyLock;

/// ActionDispatch's scope levels: where a route is being declared.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Level {
    #[default]
    Plain,
    Resources,
    Resource,
    Nested,
    Member,
    Collection,
    New,
    Root,
}

/// A route's `(.:format)` suffix: optional (the default), required or absent.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Format {
    #[default]
    Optional,
    Required,
    Off,
}

/// A requirement or condition as written (`id: /\d+/`), with the key it constrains; a constraint object or lambda,
/// which constrains the whole request, has none.
#[derive(Clone, Debug, PartialEq)]
pub struct Constraint {
    pub key: Option<String>,
    pub text: String,
    /// Whether its value is a regular expression literal, which a nested resource's parameter takes over.
    pub regexp: bool,
    /// Whether the route or its resource declares it, rather than a block (whose constraints are its scope's).
    pub own: bool,
}

/// A `constraints` block's (`keyed`) identity: the keys it constrains, sorted, then each constraint object or lambda as written up
/// to its arguments or block (`AdminConstraint.new`, `lambda`), so changing a value modifies the block rather than
/// replacing it, and adding another block doesn't renumber it.
pub fn identity(constraints: &[Constraint], keyed: bool) -> Option<String> {
    if !keyed {
        return None;
    }
    let mut keys: Vec<&str> = constraints.iter().filter_map(|c| c.key.as_deref()).collect();
    keys.sort_unstable();
    keys.dedup();
    let objects = constraints.iter().filter(|c| c.key.is_none()).map(|c| {
        // Grouping parentheses, `((AdminConstraint.new(role: :admin)))`, aren't part of the object.
        let text = c.text.trim().trim_start_matches(|ch: char| ch == '(' || ch.is_whitespace());
        match text.split(|ch: char| ch.is_whitespace() || matches!(ch, '(' | ')' | '{')).next() {
            Some(head) if !head.is_empty() => head,
            _ => c.text.trim(),
        }
    });
    Some(keys.into_iter().chain(objects).collect::<Vec<_>>().join(", "))
}

#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub path: String,
    pub shallow_path: Option<String>,
    pub as_: Option<String>,
    pub shallow_prefix: Option<String>,
    pub module: Option<String>,
    pub controller: Option<String>,
    pub action: Option<String>,
    /// Requirements as written: `subdomain: "api"`, `id: /\d+/`, a constraint object. Those a resource adds are
    /// `own`, which its routes list as their own; a block's are its constrained scope's (`scope`).
    pub constraints: Vec<Constraint>,
    pub defaults: Vec<String>,
    /// Ruby conditions the routes are declared under: `if Rails.env.development?`.
    pub conditions: Vec<String>,
    pub shallow: bool,
    pub level: Level,
    pub resource: Option<Rc<Resource>>,
    /// Shallow resources among the enclosing resource scopes.
    pub shallow_depth: usize,
    pub only: Option<Vec<String>>,
    pub except: Option<Vec<String>>,
    pub via: Option<Vec<String>>,
    pub format: Option<Format>,
    /// The innermost block that gives its routes constraints (see `Mapper::constrained`).
    pub scope: Option<Rc<Scope>>,
}

static SQUEEZE: LazyLock<Regex> = LazyLock::new(|| Regex::new("/+").unwrap());
static OPTIONAL_SLASH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/(\(+)/?").unwrap());
static LEADING_OPTIONAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\(+)/").unwrap());
static ALL_OPTIONAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\(+[^)]+\))(\(+/:[^)]+\))*$").unwrap());

/// `ActionDispatch::Routing::Mapper.normalize_path`: one leading slash, no
/// repeated or trailing ones, and `/(` turned into `(/`, except that a path
/// made only of optional segments keeps its leading `/`.
pub fn normalize_path(path: &str) -> String {
    let mut path = SQUEEZE.replace_all(&format!("/{path}"), "/").into_owned();
    if path != "/" && path.ends_with('/') {
        path.pop();
    }
    let path = OPTIONAL_SLASH.replace_all(&path, "$1/").into_owned();
    if ALL_OPTIONAL.is_match(&path) {
        return LEADING_OPTIONAL.replace(&path, "/$1").into_owned();
    }
    path
}

/// `Mapper.normalize_name`: a path as a route name segment.
pub fn normalize_name(name: &str) -> String {
    normalize_path(name)[1..].replace('/', "_")
}

pub fn join_path(parent: &str, child: &str) -> String {
    normalize_path(&format!("{parent}/{child}"))
}

pub fn join_name(parent: Option<&str>, child: &str) -> String {
    match parent {
        Some(parent) => format!("{parent}_{child}"),
        None => child.to_owned(),
    }
}

impl Frame {
    /// Whether this is a resource's own scope, where nested declarations nest.
    pub fn resource_scope(&self) -> bool {
        matches!(self.level, Level::Resources | Level::Resource)
    }

    /// Whether the scope is a resource's collection, member or new action.
    pub fn resource_method_scope(&self) -> bool {
        matches!(self.level, Level::Collection | Level::Member | Level::New)
    }

    pub fn canonical_action(&self, action: Option<&str>) -> bool {
        self.resource_method_scope() && action.is_some_and(|a| ["index", "create", "new", "show", "update", "destroy"].contains(&a))
    }

    /// The parts of a route name, in order, for this level: `Scope#action_name`.
    pub fn action_name<'a>(
        &self,
        name_prefix: Option<&'a str>,
        prefix: Option<&'a str>,
        collection: Option<&'a str>,
        member: Option<&'a str>,
    ) -> Vec<Option<&'a str>> {
        match self.level {
            Level::Nested => vec![name_prefix, prefix],
            Level::Collection => vec![prefix, name_prefix, collection],
            Level::New => vec![prefix, Some("new"), name_prefix, member],
            Level::Member => vec![prefix, name_prefix, member],
            Level::Root => vec![name_prefix, collection, prefix],
            _ => vec![name_prefix, member, prefix],
        }
    }

    /// The module-qualified controller: `admin/photos` in `namespace :admin`;
    /// a leading `/` opts out of the module.
    pub fn qualify(&self, controller: &str) -> String {
        match (controller.strip_prefix('/'), &self.module) {
            (Some(absolute), _) => absolute.to_owned(),
            (None, Some(module)) => format!("{module}/{controller}"),
            (None, None) => controller.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Constraint, identity, normalize_path};

    #[test]
    fn identifies_a_constraints_block_by_its_keys_or_objects() {
        let constraint = |key: Option<&str>, text: &str| Constraint {
            key: key.map(str::to_owned),
            text: text.to_owned(),
            regexp: false,
            own: false,
        };
        let of = |constraints: &[Constraint]| identity(constraints, true).unwrap();
        assert_eq!(
            of(&[
                constraint(Some("subdomain"), "subdomain: \"api\""),
                constraint(Some("id"), "id: /\\d+/")
            ]),
            "id, subdomain"
        );
        for (text, head) in [
            ("AdminConstraint.new(role: :admin)", "AdminConstraint.new"),
            ("((AdminConstraint.new(role: :staff)))", "AdminConstraint.new"),
            ("lambda { |request| request.ssl? }", "lambda"),
            ("(->(request) { request.ssl? })", "->"),
            ("((AdminConstraint.new))", "AdminConstraint.new"),
            ("DOMAINS", "DOMAINS"),
            ("(DOMAINS)", "DOMAINS"),
        ] {
            assert_eq!(of(&[constraint(None, text)]), head, "{text}");
        }
        assert_eq!(identity(&[constraint(Some("ip"), "ip: /10\\./")], false), None);
    }

    #[test]
    fn normalizes_paths_as_actiondispatch_does() {
        assert_eq!(normalize_path(""), "/");
        assert_eq!(normalize_path("//photos//new/"), "/photos/new");
        assert_eq!(normalize_path("(:locale)"), "/(:locale)");
        assert_eq!(normalize_path("/(:locale)/photos"), "(/:locale)/photos");
    }
}
