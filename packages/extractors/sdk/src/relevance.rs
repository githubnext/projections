//! Relevance hints: globs, relative to the definition's project, naming the files whose changes may change what an
//! extractor shows (`*` within a path segment, `**` across them; a pattern naming a directory holds everything in it).
//! They are soft. They never limit what an extractor reads, and an extraction never fails because they are wrong:
//! `projections explore --sweep` samples the changes that touch them, and a few that don't, so a hint that misses
//! files the extractor reads shows. Each built-in declares its own default from its inputs, beside its descriptor, and a
//! definition's `relevance` replaces it.
//!
//! A path an input names is a literal, and an input's globs are the SDK's ([`crate::paths::glob`]: only `*`, `**` and
//! `?` are special), while hints are globs where `[`, `]`, `{` and `}` are special too: [`named`], [`path`] and
//! [`under_input`] escape what an input names ([`literal`]), and [`globs`] what it matches ([`glob`]).

use serde_json::Value;

/// `path` as a hint naming exactly it: each of `*?[]{}` in a one-character class.
pub fn literal(path: &str) -> String {
    escape(path, &['*', '?', '[', ']', '{', '}'])
}

/// An SDK glob ([`crate::paths::glob`]) as a hint matching the same paths: `[]{}`, literal there, escaped.
pub fn glob(pattern: &str) -> String {
    escape(pattern, &['[', ']', '{', '}'])
}

fn escape(text: &str, special: &[char]) -> String {
    text.chars()
        .map(|c| if special.contains(&c) { format!("[{c}]") } else { c.to_string() })
        .collect()
}

/// `patterns` within `directory`, a path relative to the project already escaped as a hint ([`literal`], [`path`],
/// [`parent`] of either): the patterns themselves for the project (`.` or empty).
pub fn under(directory: &str, patterns: &[&str]) -> Vec<String> {
    let directory = normalize(directory);
    patterns
        .iter()
        .map(|pattern| {
            if directory.is_empty() {
                (*pattern).to_owned()
            } else {
                format!("{directory}/{pattern}")
            }
        })
        .collect()
}

/// `patterns` within the directory the input `name` names, the project itself when `inputs` doesn't set it.
pub fn under_input(inputs: &Value, name: &str, patterns: &[&str]) -> Vec<String> {
    under(&path(inputs, name).unwrap_or_default(), patterns)
}

/// The path the input `name` names, as a hint naming exactly it ([`literal`]).
pub fn path(inputs: &Value, name: &str) -> Option<String> {
    inputs[name].as_str().map(|path| literal(&normalize(path)))
}

/// The globs `inputs` names under `names` ([`crate::paths::glob`]), as hints matching the same paths ([`glob`]).
pub fn globs(inputs: &Value, names: &[&str]) -> Vec<String> {
    strings(inputs, names).iter().map(|pattern| glob(&normalize(pattern))).collect()
}

/// The paths `inputs` names under `names`, in order, each a string or an array of strings, as hints naming exactly
/// them ([`literal`]).
pub fn named(inputs: &Value, names: &[&str]) -> Vec<String> {
    strings(inputs, names).iter().map(|path| literal(&normalize(path))).collect()
}

/// The strings `inputs` holds under `names`, in order, each a string or an array of strings, those naming nothing
/// (the project itself) left out.
fn strings(inputs: &Value, names: &[&str]) -> Vec<String> {
    names
        .iter()
        .flat_map(|name| match &inputs[*name] {
            Value::String(path) => vec![path.clone()],
            Value::Array(paths) => paths.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
            _ => Vec::new(),
        })
        .filter(|path| !normalize(path).is_empty())
        .collect()
}

/// The paths `inputs` names under `names` ([`named`]), else `otherwise` when it names none.
pub fn named_or(inputs: &Value, names: &[&str], otherwise: Vec<String>) -> Vec<String> {
    let paths = named(inputs, names);
    if paths.is_empty() { otherwise } else { paths }
}

/// The directory holding `path`, relative to the project: `.` for a file at its root.
pub fn parent(path: &str) -> String {
    match normalize(path).rsplit_once('/') {
        Some((directory, _)) => directory.to_owned(),
        None => ".".to_owned(),
    }
}

/// `path` without a leading `./` or a trailing `/`; empty for the project itself.
fn normalize(path: &str) -> String {
    let mut path = path.trim_end_matches('/');
    while let Some(rest) = path.strip_prefix("./") {
        path = rest;
    }
    if path == "." { String::new() } else { path.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn patterns_go_under_a_directory_or_stay_at_the_project() {
        assert_eq!(under(".", &["go.mod"]), ["go.mod"]);
        assert_eq!(under("", &["go.mod"]), ["go.mod"]);
        assert_eq!(
            under("./services/api/", &["go.mod", "**/*.go"]),
            ["services/api/go.mod", "services/api/**/*.go"]
        );
        assert_eq!(
            under_input(&json!({"root": "apps/web"}), "root", &["mix.exs"]),
            ["apps/web/mix.exs"]
        );
        assert_eq!(under_input(&json!({}), "root", &["mix.exs"]), ["mix.exs"]);
    }

    #[test]
    fn named_inputs_and_their_directories() {
        let inputs = json!({"schema": "./db/schema.rb", "schemas": ["a.prisma", 3, "b/"], "other": true});
        assert_eq!(
            named(&inputs, &["schema", "schemas", "other", "missing"]),
            ["db/schema.rb", "a.prisma", "b"]
        );
        assert_eq!(named_or(&inputs, &["schema"], Vec::new()), ["db/schema.rb"]);
        assert_eq!(named_or(&inputs, &["missing"], under(".", &["x"])), ["x"]);
        assert_eq!(parent("db/schema.rb"), "db");
        assert_eq!(parent("Gemfile.lock"), ".");
    }

    #[test]
    fn what_inputs_name_is_escaped_as_hints() {
        // A literal path names exactly itself; an SDK glob keeps its `*`, `**` and `?`, and nothing else.
        let inputs = json!({"page": "app/[id]/page.tsx", "include": ["src/{a,b}/**/*.ts?"], "root": "web/[slug]"});
        assert_eq!(named(&inputs, &["page"]), ["app/[[]id[]]/page.tsx"]);
        assert_eq!(literal("a*b?.{c}"), "a[*]b[?].[{]c[}]");
        assert_eq!(globs(&inputs, &["include"]), ["src/[{]a,b[}]/**/*.ts?"]);
        assert_eq!(under_input(&inputs, "root", &["mix.exs"]), ["web/[[]slug[]]/mix.exs"]);
        assert_eq!(path(&inputs, "page").map(|page| parent(&page)).as_deref(), Some("app/[[]id[]]"));
    }
}
