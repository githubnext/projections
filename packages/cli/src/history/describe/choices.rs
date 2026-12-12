//! What a choice shows: the pair it resolves to from what the repository
//! says, the choice a repository opens on, why a choice doesn't apply here,
//! and the choice a pair is. [`super::names`] says what each is called.

use serde_json::Value;

use super::{Facts, Opening};
use crate::history::WORKING_TREE;

/// The choices every repository may offer, besides its bookmarks, in the order they are listed.
pub const STANDARD: [&str; 5] = ["now", "uncommitted", "branch", "last-commit", "release"];

/// A Before → After pair, or one revision (`after` alone).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pair {
    pub before: Option<String>,
    pub after: String,
}

impl Pair {
    pub fn new(before: Option<&str>, after: &str) -> Self {
        Self {
            before: before.map(str::to_owned),
            after: after.to_owned(),
        }
    }
}

/// A choice: its identity (`now`, `uncommitted`, `branch`, `pr:<n>`, `last-commit`, `release`, `bookmark:<id>`,
/// `pair:<before>..<after>` or `custom`) and, for one the repository can't resolve again (a pull request, two
/// revisions), its pair and title.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    pub id: String,
    pub pair: Option<Pair>,
    pub title: Option<String>,
}

impl Choice {
    pub fn id(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            ..Self::default()
        }
    }
}

/// A `pair:<before>..<after>` identity's pair: the last `..` that leaves a nonempty after.
pub fn pair_of(id: &str) -> Option<Pair> {
    let names = id.strip_prefix("pair:")?;
    if names.contains(['\n', '\r', '\u{2028}', '\u{2029}']) || names.len() < 3 {
        return None;
    }
    let bytes = names.as_bytes();
    let at = (0..=names.len() - 3).rev().find(|at| bytes[*at] == b'.' && bytes[at + 1] == b'.')?;
    let before = &names[..at];
    Some(Pair::new((!before.is_empty()).then_some(before), &names[at + 2..]))
}

pub(super) fn suggestion<'a>(facts: &'a Facts, source: &str) -> Option<&'a Value> {
    facts.pairs["suggestions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|item| item["source"] == source && item.get("error").is_none())
}

pub(super) fn bookmark<'a>(facts: &'a Facts, id: &str) -> Option<&'a Value> {
    facts.pairs["bookmarks"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|item| item["id"] == id)
}

fn listed_pair(item: &Value) -> Pair {
    Pair::new(item["before"].as_str(), item["after"].as_str().unwrap_or(WORKING_TREE))
}

/// Whether `HEAD` is ahead of the default branch: on another branch whose merge base isn't `HEAD`.
pub(super) fn ahead(facts: &Facts) -> bool {
    matches!((&facts.state.merge_base, &facts.state.head), (Some(base), Some(head)) if base != head)
}

/// The pair a choice shows now, or none when it doesn't apply here (Branch changes on the default branch, say).
pub fn resolve(choice: &Choice, facts: &Facts) -> Option<Pair> {
    let id = choice.id.as_str();
    let head = facts.state.head.is_some();
    match id {
        "now" => Some(Pair::new(None, WORKING_TREE)),
        "uncommitted" => head.then(|| Pair::new(Some("HEAD"), WORKING_TREE)),
        "branch" => facts.state.merge_base.as_deref().map(|base| Pair::new(Some(base), WORKING_TREE)),
        "last-commit" => suggestion(facts, "parent").map(listed_pair),
        "release" => suggestion(facts, "tag").map(listed_pair),
        "custom" => choice.pair.clone(),
        _ if id.starts_with("pr:") => choice.pair.clone(),
        _ if id.starts_with("pair:") => choice.pair.clone().or_else(|| pair_of(id)),
        _ => id.strip_prefix("bookmark:").and_then(|key| bookmark(facts, key)).map(listed_pair),
    }
}

/// Why a choice doesn't apply here; none when it does.
pub fn unavailable(choice: &Choice, facts: &Facts) -> Option<String> {
    if resolve(choice, facts).is_some() {
        return None;
    }
    let state = &facts.state;
    Some(match choice.id.as_str() {
        "uncommitted" | "last-commit" if state.head.is_some() => "no earlier commit".to_owned(),
        "uncommitted" | "last-commit" => "no commits yet".to_owned(),
        "branch" => match (&state.branch, &state.default_branch) {
            (Some(branch), Some(default)) if branch == default => format!("you're on {branch}"),
            (None, Some(_)) if state.head.is_some() => "HEAD is detached".to_owned(),
            (_, Some(default)) => format!("no merge base with {default}"),
            _ => "no default branch".to_owned(),
        },
        "release" => "no earlier tag".to_owned(),
        id if id.starts_with("bookmark:") => format!("there is no bookmark {}", &id["bookmark:".len()..]),
        _ => "not here".to_owned(),
    })
}

/// The choice a repository opens on before anyone picks, by the host's opening policy.
pub fn automatic(facts: &Facts, opening: Opening) -> Choice {
    match opening {
        Opening::LocalEdits => {
            if ahead(facts) {
                Choice::id("branch")
            } else if facts.state.dirty && facts.state.head.is_some() {
                Choice::id("uncommitted")
            } else {
                Choice::id("now")
            }
        }
        Opening::Review => suggested(facts),
    }
}

/// The pair the repository suggests (`GET /api/pairs`' default), as the choice it is.
fn suggested(facts: &Facts) -> Choice {
    let default = &facts.pairs["default"];
    let pair = listed_pair(default);
    match default["source"].as_str().unwrap_or_default() {
        "merge-base" => Choice::id("branch"),
        "working-tree" => Choice::id("uncommitted"),
        "parent" => Choice::id("last-commit"),
        "tag" => Choice::id("release"),
        "now" => Choice::id("now"),
        "bookmark" => Choice::id(&format!("bookmark:{}", default["bookmark"].as_str().unwrap_or_default())),
        _ => Choice {
            id: format!("pair:{}..{}", pair.before.as_deref().unwrap_or_default(), pair.after),
            title: Some("The latest commit".to_owned()),
            pair: Some(pair),
        },
    }
}

/// The choice a pair is, when one names it, else two revisions (`custom`).
pub fn identify(pair: &Pair, facts: &Facts) -> Choice {
    for id in STANDARD {
        if resolve(&Choice::id(id), facts).as_ref() == Some(pair) {
            return Choice::id(id);
        }
    }
    let marked = facts.pairs["bookmarks"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|item| listed_pair(item) == *pair)
        .and_then(|item| item["id"].as_str());
    match marked {
        Some(id) => Choice::id(&format!("bookmark:{id}")),
        None => Choice {
            id: "custom".to_owned(),
            pair: Some(pair.clone()),
            title: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pair_identity_names_its_revisions() {
        assert_eq!(pair_of("pair:a..b"), Some(Pair::new(Some("a"), "b")));
        assert_eq!(pair_of("pair:..HEAD"), Some(Pair::new(None, "HEAD")));
        assert_eq!(pair_of("pair:HEAD~1..HEAD"), Some(Pair::new(Some("HEAD~1"), "HEAD")));
        assert_eq!(pair_of("pair:a..."), Some(Pair::new(Some("a"), ".")));
        assert_eq!(pair_of("pair:ab"), None);
        assert_eq!(pair_of("branch"), None);
    }
}
