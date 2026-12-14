//! What a view shows, described once for every surface (`GET /api/view`): the
//! choice and whether it applies here, the default branch, its commit and the
//! merge base, both sides named, the commits between them, the definition the
//! view applies and the comparison modes in order. The viewer's header, the
//! agent's `current_view` and screenshots, and VS Code's projection tabs all
//! render this, so they can't name the same view differently. What differs
//! between them on purpose is an input: the choice a host opens on
//! ([`Opening`]) and how much its label says ([`Verbosity`]).

mod branch;
pub mod choices;
pub mod names;
pub mod sides;

use std::path::PathBuf;

use anyhow::Result;
use serde_json::{Value, json};

use super::{State, WORKING_TREE, direction};
use crate::runtime::Runner;
use choices::{Choice, Pair};

/// The choice a host opens on before anyone picks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Opening {
    /// What the repository suggests reviewing: a bookmark, the branch since the default branch, the previous tag, the
    /// last commit, then uncommitted changes (the viewer and the agent).
    #[default]
    Review,
    /// The person's own work: Branch changes when ahead, else Uncommitted changes with edits, else Current state
    /// (VS Code's projection tabs).
    LocalEdits,
}

impl Opening {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "review" => Some(Self::Review),
            "local-edits" => Some(Self::LocalEdits),
            _ => None,
        }
    }
}

/// How much a view's one-line label says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Verbosity {
    /// `Branch changes`.
    Compact,
    /// `Branch changes · main → your files · 3 commits`.
    #[default]
    Full,
}

impl Verbosity {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "compact" => Some(Self::Compact),
            "full" => Some(Self::Full),
            _ => None,
        }
    }
}

/// What to describe: a choice, two revisions or neither (the choice the host opens on), and how it is shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Request {
    pub choice: Option<String>,
    pub before: Option<String>,
    pub after: Option<String>,
    /// A pull request's or a found pair's title, which the repository can't name again.
    pub title: Option<String>,
    pub projection: Option<String>,
    pub opening: Opening,
    pub verbosity: Verbosity,
    /// The revision whose definition extracts every side; the working tree's when none.
    pub definition_revision: Option<String>,
    /// A renderer scenario shown instead of the pair.
    pub scenario: Option<String>,
    /// The pair asked for stays as it is rather than the choice resolving again (a view keeping what it shows).
    pub hold: bool,
    /// A host pinned the pair to one of its views (a tab): it stays as it is, and its title says so.
    pub pinned: bool,
    /// List every choice the repository offers, each with whether it applies here.
    pub choices: bool,
}

/// What the repository says, read once per description.
pub struct Facts<'a> {
    pub(crate) runner: &'a Runner,
    pub(crate) root: PathBuf,
    /// `GET /api/pairs`' response.
    pub(crate) pairs: Value,
    pub(crate) state: State,
    /// The default branch's tip, which is newer than the merge base once the default branch moves on.
    pub(crate) base_commit: Option<String>,
    /// How many commits `HEAD` is ahead of the merge base with the default branch.
    pub(crate) ahead: Option<u64>,
}

impl<'a> Facts<'a> {
    pub fn read(runner: &'a Runner, projection: Option<&str>) -> Result<Self> {
        let root = runner.repository_root()?;
        let (pairs, state) = super::gather(runner, projection)?;
        let base_commit = state.default_branch.as_deref().and_then(|base| runner.resolve(&root, base).ok());
        let ahead = state.merge_base.as_deref().and_then(|base| count(runner, &root, base, "HEAD"));
        Ok(Self {
            runner,
            root,
            pairs,
            state,
            base_commit,
            ahead,
        })
    }
}

/// How many commits `after` has that `before` hasn't.
fn count(runner: &Runner, root: &std::path::Path, before: &str, after: &str) -> Option<u64> {
    runner
        .git_text(root, &["rev-list", "--count", "--end-of-options", &format!("{before}..{after}")])
        .ok()
        .and_then(|text| text.trim().parse().ok())
}

/// How many committed changes separate the displayed pair, using HEAD for a working-tree After.
fn pair_commits(facts: &Facts, pair: &Pair) -> Option<u64> {
    pair.before.as_deref().filter(|before| *before != WORKING_TREE).and_then(|before| {
        let after = if pair.after == WORKING_TREE { "HEAD" } else { pair.after.as_str() };
        count(facts.runner, &facts.root, before, after)
    })
}

/// The choice asked for and the pair it shows, or the host's opening choice when none was asked for (or the one asked
/// for doesn't apply here: then also why).
fn chosen(request: &Request, facts: &Facts) -> (Choice, Pair, bool, Option<(String, String)>) {
    let given = (request.before.is_some() || request.after.is_some())
        .then(|| Pair::new(request.before.as_deref(), request.after.as_deref().unwrap_or(WORKING_TREE)));
    let asked = match (&request.choice, &given) {
        (Some(id), pair) => Some(Choice {
            id: id.clone(),
            pair: pair.clone(),
            title: request.title.clone(),
        }),
        (None, Some(pair)) => Some(choices::identify(pair, facts)),
        (None, None) => None,
    };
    if let Some(choice) = asked {
        // A pinned pair shows what it held; a choice otherwise resolves again, since refs move.
        let pair = given
            .clone()
            .filter(|_| request.pinned || request.hold)
            .or_else(|| choices::resolve(&choice, facts));
        match pair {
            Some(pair) => return (choice, pair, false, None),
            None => {
                let reason = choices::unavailable(&choice, facts).unwrap_or_default();
                let requested = (choice.id.clone(), reason);
                let (choice, pair) = opening(request, facts);
                return (choice, pair, true, Some(requested));
            }
        }
    }
    let (choice, pair) = opening(request, facts);
    (choice, pair, true, None)
}

fn opening(request: &Request, facts: &Facts) -> (Choice, Pair) {
    let choice = choices::automatic(facts, request.opening);
    let pair = choices::resolve(&choice, facts).unwrap_or_else(|| Pair::new(None, WORKING_TREE));
    (choice, pair)
}

/// The definition a view applies, as a tagged source, with the projection's uncommitted edits.
fn definition(request: &Request, facts: &Facts) -> Value {
    if let Some(scenario) = &request.scenario {
        return json!({
            "source": "scenario", "scenario": scenario, "revision": WORKING_TREE,
            "text": "the working tree's, which made the scenario's documents",
        });
    }
    let edits = request
        .projection
        .as_deref()
        .and_then(|projection| super::edits::definition_edits(facts.runner, &facts.root).remove(projection));
    let state = edits.as_ref().map(|edits| edits.state);
    let revision = request.definition_revision.as_deref().unwrap_or(WORKING_TREE);
    let (source, text) = match (revision, state) {
        (WORKING_TREE, Some("edited")) => ("working-tree", "the working tree's, with its uncommitted edits".to_owned()),
        (WORKING_TREE, Some(_)) => ("working-tree", "the working tree's: it isn't committed yet".to_owned()),
        (WORKING_TREE, None) => ("working-tree", "the working tree's, which has no uncommitted edits".to_owned()),
        (revision, Some("edited")) => (
            "revision",
            format!("{revision}'s: the definition's uncommitted edits are not applied"),
        ),
        (revision, _) => ("revision", format!("{revision}'s")),
    };
    json!({
        "source": source,
        "revision": revision,
        "edits": state,
        "editsKey": edits.and_then(|edits| edits.key),
        "applied": source == "working-tree",
        "text": text,
    })
}

/// One choice as a list (a picker, a side bar) shows it: cheap, with refs not named by Git.
fn listed(choice: &Choice, facts: &Facts, selected: &str) -> Value {
    let pair = choices::resolve(choice, facts);
    let detail = names::detail(choice, facts, pair.as_ref(), None, facts.ahead);
    json!({
        "id": choice.id,
        "name": names::name(choice, facts, pair.as_ref()),
        "detail": detail,
        "icon": names::icon(choice),
        "meaning": names::meaning(choice, facts),
        "fact": names::fact(choice, facts, pair.as_ref(), facts.ahead),
        "available": pair.is_some(),
        "reason": choices::unavailable(choice, facts),
        "pair": pair.map(|pair| json!({"before": pair.before, "after": pair.after})),
        "selected": choice.id == selected,
    })
}

/// Every choice the repository offers for the projection, in order: the standard ones, then its bookmarks.
fn every_choice(request: &Request, facts: &Facts, selected: &str) -> Value {
    let bookmarks = facts.pairs["bookmarks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| request.projection.as_deref().is_none_or(|id| item["projectionId"] == id))
        .filter_map(|item| item["id"].as_str())
        .map(|id| Choice::id(&format!("bookmark:{id}")));
    let all: Vec<Choice> = choices::STANDARD.iter().map(|id| Choice::id(id)).chain(bookmarks).collect();
    Value::Array(all.iter().map(|choice| listed(choice, facts, selected)).collect())
}

/// Describes what `request` shows in the repository `facts` read.
pub fn describe_with(request: &Request, facts: &Facts) -> Value {
    let (choice, pair, automatic, requested) = chosen(request, facts);
    let before = pair.before.as_deref().map(|reference| sides::side(facts, reference));
    let after = sides::side(facts, &pair.after);
    let names = Some((before.as_ref().map(|side| side.name.as_str()), after.name.as_str()));
    let name = names::name(&choice, facts, Some(&pair));
    let commits = pair_commits(facts, &pair);
    let detail = names::detail(&choice, facts, Some(&pair), names, commits);
    let full = if detail.is_empty() {
        name.clone()
    } else {
        format!("{name} · {detail}")
    };
    let title = std::iter::once(full.clone())
        .chain(std::iter::once(names::pair_label(&pair)))
        .chain(request.pinned.then(|| "Pinned to this tab".to_owned()))
        .collect::<Vec<_>>()
        .join("\n");
    let base = facts.state.default_branch.as_deref();
    let text = match request.verbosity {
        Verbosity::Compact => name.clone(),
        Verbosity::Full => full.clone(),
    };
    let mut description = json!({
        "choice": {
            "id": choice.id,
            "name": name,
            "detail": detail,
            "text": full,
            "icon": names::icon(&choice),
            "title": title,
            "meaning": names::meaning(&choice, facts),
            "fact": names::fact(&choice, facts, Some(&pair), commits),
            "size": names::size(&choice, facts, Some(&pair), commits),
            "pairTitle": choice.title,
            "automatic": automatic,
        },
        "pair": {"before": pair.before, "after": pair.after},
        "before": before.as_ref().map(sides::Side::json),
        "after": after.json(),
        "base": {
            "ref": base,
            "commit": facts.base_commit,
            "mergeBase": facts.state.merge_base,
            "headMergeBase": base.and_then(|base| {
                facts
                    .runner
                    .git_text(&facts.root, &["merge-base", "--end-of-options", "HEAD", base])
                    .ok()
                    .map(|commit| commit.trim().to_owned())
            }),
            "ahead": facts.ahead,
        },
        "head": {"commit": facts.state.head, "branch": facts.state.branch, "dirty": facts.state.dirty},
        "uncommitted": {"changed": facts.state.changed, "untracked": facts.state.untracked},
        "commits": commits,
        "single": pair.before.is_none(),
        "backwards": pair.before.as_deref().is_some_and(|before| direction(facts.runner, &facts.root, before, &pair.after)),
        "pinned": request.pinned,
        "definition": definition(request, facts),
        "modes": crate::view::modes::described(),
        "text": text,
    });
    if let Some((id, reason)) = requested {
        let asked = Choice::id(&id);
        description["requested"] = json!({"id": id, "name": names::name(&asked, facts, None), "reason": reason});
    }
    if request.choices {
        description["choices"] = every_choice(request, facts, &choice.id);
    }
    description
}

/// Describes what `request` shows in the repository.
pub fn describe(runner: &Runner, request: &Request) -> Result<Value> {
    let facts = Facts::read(runner, request.projection.as_deref())?;
    Ok(describe_with(request, &facts))
}

/// A saved document's view, described as a repository's is, from the document alone: its revisions named by their
/// commits (the repository here may not have them), nothing counted, and its own definition.
pub fn describe_document(before: Option<&str>, after: &str) -> Value {
    let side = |reference: &str| {
        let working = reference == WORKING_TREE;
        sides::Side {
            reference: reference.to_owned(),
            kind: if working { "working-tree" } else { "commit" },
            name: if working {
                "Working tree".to_owned()
            } else {
                sides::short(reference)
            },
            commit: (!working).then(|| reference.to_owned()),
            subject: None,
            date: None,
            age: None,
            changes: None,
        }
    };
    let (before, after) = (before.map(side), side(after));
    let name = if before.is_some() { "Saved comparison" } else { "Saved extraction" };
    let detail = match &before {
        Some(before) => format!("{} → {}", before.name, after.name),
        None => after.name.clone(),
    };
    let text = format!("{name} · {detail}");
    json!({
        "choice": {
            "id": "document", "name": name, "detail": detail, "text": text, "icon": "file",
            "title": text, "meaning": "A saved document: nothing is extracted or compared here.", "fact": "",
            "size": null, "pairTitle": null, "automatic": false,
        },
        "pair": {"before": before.as_ref().map(|side| side.reference.clone()), "after": after.reference},
        "before": before.as_ref().map(sides::Side::json),
        "after": after.json(),
        "base": {"ref": null, "commit": null, "mergeBase": null, "headMergeBase": null, "ahead": null},
        "head": {"commit": null, "branch": null, "dirty": false},
        "uncommitted": {"changed": 0, "untracked": 0},
        "commits": null,
        "single": before.is_none(),
        "backwards": false,
        "pinned": false,
        "definition": {"source": "document", "text": "the saved document's own"},
        "modes": crate::view::modes::described(),
        "text": text,
    })
}

/// A side as an agent reads it: the ref the pair names (a commit shortened) and how hosts name it.
fn side_line(side: &Value) -> String {
    let reference = side["ref"].as_str().unwrap_or_default();
    let short = if sides::full_commit(reference) {
        sides::short(reference)
    } else {
        reference.to_owned()
    };
    match side["text"].as_str() {
        Some(text) => format!("{short} ({text})"),
        None => short,
    }
}

/// What a view shows, for an agent's `current_view`: its choice and the revisions it resolved to, or the scenario it
/// shows instead.
pub fn showing_lines(description: &Value, scenario: Option<&str>) -> Vec<String> {
    if let Some(scenario) = scenario {
        return vec![format!("Showing: the renderer scenario {scenario}, not revisions.")];
    }
    let choice = &description["choice"];
    let detail = choice["detail"].as_str().filter(|detail| !detail.is_empty());
    let shown = format!(
        "{}{}{}",
        choice["name"].as_str().unwrap_or_default(),
        detail.map(|detail| format!(" ({detail})")).unwrap_or_default(),
        if description["pinned"] == true {
            ", pinned to this tab"
        } else {
            ""
        }
    );
    let (before, after) = (&description["before"], &description["after"]);
    let resolved = |side: &Value| side["commit"].as_str().or(side["ref"].as_str()).unwrap_or_default().to_owned();
    if before.is_object() {
        vec![
            format!("Showing: {shown}. Before {} → After {}.", side_line(before), side_line(after)),
            format!("Revisions: before {}, after {}.", resolved(before), resolved(after)),
        ]
    } else {
        vec![format!(
            "Showing: {shown}. One revision, {}: nothing is compared.",
            side_line(after)
        )]
    }
}

#[cfg(test)]
mod tests;
