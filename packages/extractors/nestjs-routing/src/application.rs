//! The applications a repository bootstraps and what configures their routes: each file that calls
//! `NestFactory.create` is an application's bootstrap file, and the `setGlobalPrefix` and `enableVersioning` calls in
//! its directory give every route of its controllers its global prefix and versioning.

use crate::controllers::Versions;
use crate::scan::Call;
use crate::syntax::Expr;

/// A global prefix: the prefix, the routes it leaves out and the exclusions that couldn't be read, as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GlobalPrefix {
    pub prefix: String,
    pub exclude: Vec<Exclusion>,
    pub unread: Vec<String>,
}

/// A route the global prefix leaves out: its path, and its request method unless it is every method.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exclusion {
    pub path: String,
    pub method: Option<String>,
}

/// How an application versions its routes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Versioning {
    /// `URI`, `HEADER`, `MEDIA_TYPE` or `CUSTOM`, as `VersioningType` names them.
    pub kind: String,
    /// A URI version's prefix: `v` unless `prefix` sets another, empty for `prefix: false`.
    pub prefix: String,
    /// The `defaultVersion` a controller without a version of its own has.
    pub default: Option<Versions>,
    /// The header (`HEADER`) or media type key (`MEDIA_TYPE`) that carries a request's version.
    pub carrier: Option<String>,
}

impl Versioning {
    /// Whether a route's version is a segment of its path.
    pub fn in_path(&self) -> bool {
        self.kind == "URI"
    }
}

/// An application: its directory, its bootstrap files and the global prefix and versioning they set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Application {
    /// Its directory: its bootstrap file's, without a trailing `src` (empty at the project's root).
    pub root: String,
    /// The files that call `NestFactory.create` in it; none for the one application of a project without any.
    pub bootstraps: Vec<String>,
    pub prefix: Option<GlobalPrefix>,
    pub versioning: Option<Versioning>,
}

impl Application {
    pub fn new(root: &str) -> Self {
        Application {
            root: root.to_owned(),
            bootstraps: Vec::new(),
            prefix: None,
            versioning: None,
        }
    }

    /// Whether `file` is in its directory.
    pub fn holds(&self, file: &str) -> bool {
        self.root.is_empty() || file.strip_prefix(&self.root).is_some_and(|rest| rest.starts_with('/'))
    }
}

/// The directory of the application whose bootstrap file is `file`: the file's, without a trailing `src`.
pub fn root(file: &str) -> String {
    let directory = file.rsplit_once('/').map_or("", |(directory, _)| directory);
    match directory.strip_suffix("src") {
        Some("") => String::new(),
        Some(parent) if parent.ends_with('/') => parent.trim_end_matches('/').to_owned(),
        _ => directory.to_owned(),
    }
}

/// The index of the application `file` belongs to: the one with the deepest directory that holds it.
pub fn owner(applications: &[Application], file: &str) -> Option<usize> {
    applications
        .iter()
        .enumerate()
        .filter(|(_, application)| application.holds(file))
        .max_by_key(|(_, application)| application.root.len())
        .map(|(index, _)| index)
}

/// Whether `call` bootstraps an application.
pub fn bootstraps(call: &Call) -> bool {
    call.callee == "NestFactory.create" || call.callee.ends_with(".NestFactory.create")
}

/// The last name of a member written as `VersioningType.URI` or `RequestMethod.GET`.
fn member(text: &str) -> &str {
    text.rsplit('.').next().unwrap_or(text)
}

/// The global prefix a `setGlobalPrefix` call sets, or why it can't be read.
pub fn global_prefix(call: &Call) -> Result<GlobalPrefix, String> {
    let Some(Expr::Str(prefix)) = call.arguments.first() else {
        return Err("the global prefix is computed".to_owned());
    };
    let mut global = GlobalPrefix {
        prefix: prefix.clone(),
        exclude: Vec::new(),
        unread: Vec::new(),
    };
    let exclude = match call.arguments.get(1) {
        None => return Ok(global),
        Some(options) => options.get("exclude"),
    };
    match exclude {
        Some(Expr::Array(items)) => {
            for item in items {
                match exclusion(item) {
                    Some(exclusion) => global.exclude.push(exclusion),
                    None => global.unread.push(item.written()),
                }
            }
        }
        Some(other) => global.unread.push(other.written()),
        None if matches!(call.arguments.get(1), Some(Expr::Object(_))) => {}
        None => global.unread.extend(call.arguments.get(1).map(Expr::written)),
    }
    Ok(global)
}

/// An `exclude` entry: a path, or `{path, method: RequestMethod.X}`.
fn exclusion(item: &Expr) -> Option<Exclusion> {
    if let Expr::Str(path) = item {
        return Some(Exclusion {
            path: path.clone(),
            method: None,
        });
    }
    let path = item.get("path")?.as_str()?.to_owned();
    let method = match item.get("method") {
        None => None,
        Some(Expr::Other(text)) if member(text) == "ALL" => None,
        Some(Expr::Other(text)) if text.contains("RequestMethod.") => Some(member(text).to_owned()),
        Some(_) => return None,
    };
    Some(Exclusion { path, method })
}

/// The versioning an `enableVersioning` call turns on (URI versioning without options), or why it can't be read.
pub fn versioning(call: &Call) -> Result<Versioning, String> {
    let Some(options) = call.arguments.first() else {
        return Ok(Versioning {
            kind: "URI".to_owned(),
            prefix: "v".to_owned(),
            default: None,
            carrier: None,
        });
    };
    let kind = match options.get("type") {
        Some(Expr::Other(text)) if ["URI", "HEADER", "MEDIA_TYPE", "CUSTOM"].contains(&member(text)) => member(text).to_owned(),
        _ => return Err("the versioning type is computed".to_owned()),
    };
    let prefix = match options.get("prefix") {
        None => "v".to_owned(),
        Some(Expr::Bool(false)) => String::new(),
        Some(Expr::Str(prefix)) => prefix.clone(),
        Some(_) => return Err("the version prefix is computed".to_owned()),
    };
    let carrier = options.get("header").or_else(|| options.get("key"));
    Ok(Versioning {
        kind,
        prefix,
        default: options.get("defaultVersion").map(Versions::of),
        carrier: carrier.map(|carrier| carrier.as_str().map_or_else(|| carrier.written(), str::to_owned)),
    })
}

/// Whether `path` (a route's path without its global prefix and version) matches an exclusion's, as
/// path-to-regexp matches it: `:name` matches one segment, and a last `*`, `*name` or `(.*)` everything after.
pub fn excluded(exclusions: &[Exclusion], path: &str, method: &str) -> bool {
    exclusions
        .iter()
        .filter(|exclusion| exclusion.method.as_deref().is_none_or(|only| only == method))
        .any(|exclusion| matches(&exclusion.path, path))
}

fn segments(path: &str) -> Vec<&str> {
    path.split('/').filter(|segment| !segment.is_empty()).collect()
}

fn matches(pattern: &str, path: &str) -> bool {
    let (pattern, path) = (segments(pattern), segments(path));
    for (index, segment) in pattern.iter().enumerate() {
        let rest = index + 1 == pattern.len();
        if rest && (segment.starts_with('*') || segment.ends_with("(.*)")) {
            let literal = if segment.starts_with('*') {
                ""
            } else {
                segment.trim_end_matches("(.*)")
            };
            return path.len() >= index && (literal.is_empty() || path.get(index).is_some_and(|part| part.starts_with(literal)));
        }
        let Some(part) = path.get(index) else {
            return false;
        };
        if !segment.starts_with(':') && segment != part {
            return false;
        }
    }
    pattern.len() == path.len()
}

#[cfg(test)]
mod tests {
    use super::{Exclusion, excluded, root};

    #[test]
    fn applications_are_named_by_their_bootstrap_file_s_directory() {
        assert_eq!(root("src/main.ts"), "");
        assert_eq!(root("main.ts"), "");
        assert_eq!(root("apps/api/src/main.ts"), "apps/api");
        assert_eq!(root("server/main.ts"), "server");
        assert_eq!(root("apps/resrc/main.ts"), "apps/resrc");
    }

    #[test]
    fn exclusions_match_parameters_and_trailing_wildcards() {
        let exclude = |path: &str, method: Option<&str>| Exclusion {
            path: path.to_owned(),
            method: method.map(str::to_owned),
        };
        let exclusions = [
            exclude("health", None),
            exclude("/users/:id", Some("GET")),
            exclude("docs/(.*)", None),
            exclude("files/*path", None),
        ];
        assert!(excluded(&exclusions, "/health", "GET"));
        assert!(!excluded(&exclusions, "/health/live", "GET"));
        assert!(excluded(&exclusions, "/users/7", "GET"));
        assert!(!excluded(&exclusions, "/users/7", "DELETE"));
        assert!(excluded(&exclusions, "/docs/api/v1", "GET"));
        assert!(excluded(&exclusions, "/files/a/b", "POST"));
        assert!(!excluded(&exclusions, "/orders", "GET"));
    }
}
