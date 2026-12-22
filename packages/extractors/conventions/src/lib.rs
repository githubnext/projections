//! The one `inputs.conventions` shape every built-in reads (`docs/contracts/conventions.md`): a team's conventions as
//! data, tier 1, or as CEL hooks, tier 2, with no code and no `--trust`. Sections mean the same in every built-in that
//! reads them: [`fields`] (data a built-in draws on its items) is shared by all of them, [`naming`] by the database
//! built-ins whose ORM derives table and column names, and [`tags`] are the documentation tags (`/// @pii`) the
//! database built-ins read as a field's source.
//!
//! Each built-in reads its conventions twice: when its definition loads, so an unknown convention or an ill-typed hook
//! fails, naming it, and when it extracts, where each convention builds a stage of its library's. The hooks run on the
//! rules interpreter ([`projections_extractor_sdk::hooks`]), linked natively: the same interpreter, checker and cost
//! meter as comparator files, with nothing that reads files, runs programs or reaches the network.

pub mod constants;
pub mod fields;
pub mod naming;
pub mod tags;

pub use projections_extractor_sdk::hooks::{DEFAULT_BUDGET, Environment, Hook, Meter, Scope, Ty, list, map};

use constants::INPUT;
use projections_extractor_sdk::{Diagnostic, Failed};
use serde_json::{Map, Value};
use std::fmt;

/// One thing wrong with a definition's conventions: where, as a JSON pointer into the definition, and what.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub pointer: String,
    pub message: String,
}

/// Everything wrong with a definition's conventions, in the order found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Problems(pub Vec<Problem>);

impl Problems {
    pub fn push(&mut self, pointer: &str, message: impl Into<String>) {
        self.0.push(Problem {
            pointer: pointer.to_owned(),
            message: message.into(),
        });
    }

    /// The rules interpreter's diagnostics about a hook, each at its own pointer.
    pub fn diagnostics(&mut self, failure: projections_extractor_sdk::hooks::Failure) {
        for diagnostic in failure {
            self.push(&diagnostic.path, diagnostic.message);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// `Ok(value)` without problems, else these problems.
    pub fn or<T>(self, value: T) -> Result<T, Problems> {
        if self.is_empty() { Ok(value) } else { Err(self) }
    }

    /// The failure a built-in reports for conventions with these problems, the definition's or those given to its
    /// stages by hand: a summary in the built-in's words ([`INVALID`]), the problems the first error's message, which
    /// stays in the run's log.
    pub fn invalid(&self) -> Failed {
        Failed {
            summary: INVALID.to_owned(),
            first: Some(Diagnostic::new(self.to_string())),
        }
    }

    /// The failure a built-in reports for a convention that failed while it drew it on an item (`on`, such as
    /// ``column `User.email` ``) declared at `path`, line `line`: a hook that ran out of budget or failed.
    pub fn failed_on(&self, on: &str, path: &str, line: usize) -> Failed {
        let mut first = Diagnostic::new(format!("{self} (on {on})"));
        if !path.is_empty() {
            first = first.at(path, Some(line as u64));
        }
        Failed {
            summary: FAILED.to_owned(),
            first: Some(first),
        }
    }
}

/// The summary of a definition whose conventions aren't valid ([`Problems::invalid`]).
pub const INVALID: &str = "inputs.conventions isn't valid: fix the convention the first error names";

/// The summary of a convention that failed while it was drawn ([`Problems::failed_on`]).
pub const FAILED: &str = "A convention failed on an item it draws on: fix its hook, as the first error says";

impl fmt::Display for Problems {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let lines: Vec<String> = self
            .0
            .iter()
            .map(|problem| format!("{}: {}", problem.pointer, problem.message))
            .collect();
        formatter.write_str(&lines.join("\n"))
    }
}

impl std::error::Error for Problems {}

/// `pointer` with `key` appended, escaped as RFC 6901 says.
pub fn pointer(pointer: &str, key: &str) -> String {
    format!("{pointer}/{}", key.replace('~', "~0").replace('/', "~1"))
}

/// Where a definition's conventions are: `/inputs/conventions`.
pub fn root() -> String {
    pointer("/inputs", INPUT)
}

/// A shared section a built-in doesn't read, and why, so a definition that names it is told.
pub struct Unread<'a> {
    pub section: &'a str,
    pub reason: &'a str,
}

/// `inputs.conventions`, when the definition has them: an object whose every section `extractor` reads (`sections`).
/// A section it doesn't read is a problem that names it, with the reason for a shared section it declines (`unread`).
pub fn sections<'a>(
    inputs: &'a Value,
    extractor: &str,
    sections: &[&str],
    unread: &[Unread],
    problems: &mut Problems,
) -> Option<&'a Map<String, Value>> {
    let conventions = inputs.get(INPUT)?;
    let Some(map) = conventions.as_object() else {
        problems.push(&root(), "Expected an object of conventions, each section by its name");
        return None;
    };
    for name in map.keys().filter(|name| !sections.contains(&name.as_str())) {
        let message = match unread.iter().find(|unread| unread.section == name) {
            Some(unread) => format!("`{extractor}` doesn't read the `{name}` convention: {}", unread.reason),
            None => format!(
                "`{extractor}` has no `{name}` convention; its conventions are {}",
                sections.iter().map(|section| format!("`{section}`")).collect::<Vec<_>>().join(", ")
            ),
        };
        problems.push(&pointer(&root(), name), message);
    }
    Some(map)
}

/// The fields `value`, an object at `at`, has beyond `allowed`, each a problem that names it.
pub(crate) fn only(value: &Map<String, Value>, allowed: &[&str], at: &str, problems: &mut Problems) {
    for key in value.keys().filter(|key| !allowed.contains(&key.as_str())) {
        problems.push(
            &pointer(at, key),
            format!(
                "Unknown field `{key}`; expected {}",
                allowed.iter().map(|name| format!("`{name}`")).collect::<Vec<_>>().join(", ")
            ),
        );
    }
}

/// A name a convention gives (a data key, a tag): an identifier of letters, digits, `_`, `-` and `.`, starting with a
/// letter, at most [`constants::MAX_NAME_LENGTH`] long.
pub(crate) fn identifier(name: &str) -> bool {
    name.len() <= constants::MAX_NAME_LENGTH
        && name.chars().next().is_some_and(|first| first.is_ascii_alphabetic())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

/// A hook's source at `at`: a string of at most [`constants::MAX_HOOK_LENGTH`] characters.
pub(crate) fn hook_source<'a>(value: &'a Value, at: &str, problems: &mut Problems) -> Option<&'a str> {
    match value.as_str() {
        Some(source) if source.chars().count() <= constants::MAX_HOOK_LENGTH && !source.trim().is_empty() => Some(source),
        Some(source) if source.trim().is_empty() => {
            problems.push(at, "Expected a CEL expression, not an empty string");
            None
        }
        Some(_) => {
            problems.push(at, format!("A hook is at most {} characters", constants::MAX_HOOK_LENGTH));
            None
        }
        None => {
            problems.push(at, "Expected a CEL expression, as a string");
            None
        }
    }
}
