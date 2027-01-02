//! The `groups` input: workflows that work together, such as a main workflow
//! and the ones that support it, drawn and compared as one unit.

use anyhow::{Result, bail};
use projections_extractor_sdk::{glob, text};
use regex::Regex;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// How workflows are grouped (`inputs.groups`), read and checked ([`Groups::read`]).
#[derive(Clone, Debug, Default)]
pub enum Groups {
    /// No groups.
    #[default]
    None,
    /// `"prefix"`: each workflow with the workflows named after it and a dash.
    Prefix,
    /// An object of group name to globs, in name order: a workflow whose path or name matches one is in that group.
    Globs(Vec<(String, Vec<Regex>)>),
}

impl Groups {
    /// The groups `input` (`inputs.groups`) declares: `"prefix"`, or an object of group name to a glob or a list of
    /// globs, each a nonempty string without NULs; none without it.
    pub fn read(input: Option<&Value>) -> Result<Self> {
        Self::declared(input).map_err(|error| crate::options::invalid_groups(&error))
    }

    /// [`Groups::read`], failing with the error itself.
    fn declared(input: Option<&Value>) -> Result<Self> {
        match input.filter(|input| !input.is_null()) {
            None => Ok(Groups::None),
            Some(Value::String(mode)) if mode == "prefix" => Ok(Groups::Prefix),
            Some(Value::Object(groups)) => {
                let mut patterns = Vec::new();
                for (group, globs) in groups {
                    let label = format!("inputs.groups.{group}");
                    let globs = match globs {
                        Value::String(pattern) => vec![text(&json!(pattern), &label)?.to_owned()],
                        other => projections_extractor_sdk::strings(other, &label)?,
                    };
                    let compiled = globs
                        .iter()
                        .map(|pattern| {
                            // A glob of workflow paths and names: a `\` in it is refused, as in a declared path.
                            projections_extractor_sdk::declared(pattern).map_err(|error| anyhow::anyhow!("{label}: {error}"))?;
                            glob(pattern)
                        })
                        .collect::<Result<Vec<_>>>()?;
                    patterns.push((group.clone(), compiled));
                }
                Ok(Groups::Globs(patterns))
            }
            Some(_) => bail!("inputs.groups must be \"prefix\" or an object of group name to globs"),
        }
    }

    /// The group of each workflow path of `paths` that has one, `paths` being `(path, name)` pairs: by prefix
    /// (`docs-bot` with `docs-bot-links` and `docs-bot-examples`), or the first group, by name, one of whose globs the
    /// path or name matches.
    pub fn assign(&self, paths: &[(String, String)]) -> BTreeMap<String, String> {
        match self {
            Groups::None => BTreeMap::new(),
            Groups::Prefix => by_prefix(paths),
            Groups::Globs(patterns) => by_globs(patterns, paths),
        }
    }
}

/// The group of each workflow path that has one, from `groups`: `"prefix"`
/// groups each workflow with the workflows named after it and a dash
/// (`docs-bot` with `docs-bot-links` and `docs-bot-examples`); an object of
/// group name to globs puts a workflow whose path or name matches one in that
/// group (the first by name, when several match).
pub fn groups(input: Option<&Value>, paths: &[(String, String)]) -> Result<BTreeMap<String, String>> {
    Ok(Groups::read(input)?.assign(paths))
}

/// `paths` are `(path, name)` pairs.
fn by_prefix(paths: &[(String, String)]) -> BTreeMap<String, String> {
    let mut groups = BTreeMap::new();
    for (path, name) in paths {
        let root = paths
            .iter()
            .map(|(_, other)| other)
            .filter(|other| name.starts_with(&format!("{other}-")))
            .min_by_key(|other| other.len());
        if let Some(root) = root {
            groups.insert(path.clone(), root.clone());
            if let Some((root_path, _)) = paths.iter().find(|(_, other)| other == root) {
                groups.insert(root_path.clone(), root.clone());
            }
        }
    }
    groups
}

fn by_globs(patterns: &[(String, Vec<Regex>)], paths: &[(String, String)]) -> BTreeMap<String, String> {
    paths
        .iter()
        .filter_map(|(path, name)| {
            let (group, _) = patterns
                .iter()
                .find(|(_, globs)| globs.iter().any(|glob| glob.is_match(path) || glob.is_match(name)))?;
            Some((path.clone(), group.clone()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn paths(names: &[&str]) -> Vec<(String, String)> {
        names
            .iter()
            .map(|name| (format!(".github/workflows/{name}.md"), (*name).to_owned()))
            .collect()
    }

    #[test]
    fn groups_by_prefix_or_globs() {
        let workflows = paths(&["docs-bot", "docs-bot-links", "docs-bot-examples", "triage", "docs"]);
        let grouped = groups(Some(&json!("prefix")), &workflows).unwrap();
        assert_eq!(grouped[".github/workflows/docs-bot-examples.md"], "docs");
        assert_eq!(grouped[".github/workflows/docs.md"], "docs");
        assert!(!grouped.contains_key(".github/workflows/triage.md"));
        let grouped = groups(
            Some(&json!({"bot": ["docs-bot*"], "ops": ".github/workflows/triage.md"})),
            &workflows,
        )
        .unwrap();
        assert_eq!(grouped[".github/workflows/docs-bot.md"], "bot");
        assert_eq!(grouped[".github/workflows/triage.md"], "ops");
        assert!(!grouped.contains_key(".github/workflows/docs.md"));
        assert!(groups(Some(&json!(3)), &workflows).is_err());
    }
}
