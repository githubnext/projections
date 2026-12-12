//! What each choice is called: its name, detail, icon, meaning and short
//! fact. Every surface names a choice from here.

use super::{
    Facts,
    choices::{Choice, Pair, bookmark, pair_of, suggestion},
    sides::counted,
};
use crate::history::WORKING_TREE;

/// The length of a commit in a choice's short fact.
const FACT_COMMIT: usize = 7;

/// A ref in a choice's detail when Git hasn't named its side.
fn short_ref(reference: &str) -> String {
    if reference == WORKING_TREE {
        return "working tree".to_owned();
    }
    if super::sides::full_commit(reference) {
        return super::sides::short(reference);
    }
    reference.to_owned()
}

/// A ref in a choice's short fact.
fn fact_ref(reference: &str) -> String {
    if reference == WORKING_TREE {
        return "working tree".to_owned();
    }
    if super::sides::full_commit(reference) {
        return reference.chars().take(FACT_COMMIT).collect();
    }
    reference.to_owned()
}

/// A ref as a pair's title line names it: `Working tree`, a short commit, or the ref.
pub fn ref_label(reference: &str) -> String {
    if reference == WORKING_TREE {
        "Working tree".to_owned()
    } else {
        short_ref(reference)
    }
}

/// `main → HEAD`, or one revision alone.
pub fn pair_label(pair: &Pair) -> String {
    match &pair.before {
        Some(before) => format!("{} → {}", ref_label(before), ref_label(&pair.after)),
        None => ref_label(&pair.after),
    }
}

/// The names Git gave a pair's sides, when it has.
pub type Names<'a> = Option<(Option<&'a str>, &'a str)>;

/// The revisions a pair compares, by name: `main → feature/auth`.
fn pair_names(pair: &Pair, names: Names) -> String {
    let before = match names {
        Some((before, _)) => before.map(str::to_owned),
        None => pair.before.as_deref().map(short_ref),
    };
    let after = names.map_or_else(|| short_ref(&pair.after), |(_, after)| after.to_owned());
    match before {
        Some(before) => format!("{before} → {after}"),
        None => after,
    }
}

/// The files a working-tree side reads as, for people.
const YOUR_FILES: &str = "your files";

/// How many files are uncommitted.
fn changes(facts: &Facts) -> u64 {
    facts.state.changed + facts.state.untracked
}

/// A choice's name: `Current state`, `Uncommitted changes`, `Branch changes`, `PR #12`, `Last commit`, `Since v1.0`,
/// `Bookmark: …`, a recent commit's subject or its revisions, `Two revisions`.
pub fn name(choice: &Choice, facts: &Facts, pair: Option<&Pair>) -> String {
    let id = choice.id.as_str();
    match id {
        "now" => "Current state".to_owned(),
        "uncommitted" => "Uncommitted changes".to_owned(),
        "branch" => "Branch changes".to_owned(),
        "last-commit" => "Last commit".to_owned(),
        // The pair's own Before: a held `v1 → v2` stays `Since v1` after a newer release.
        "release" => match pair
            .and_then(|pair| pair.before.as_deref())
            .or_else(|| suggestion(facts, "tag").and_then(|item| item["before"].as_str()))
        {
            Some(tag) => format!("Since {}", short_ref(tag.trim_start_matches("refs/tags/"))),
            None => "Release".to_owned(),
        },
        _ if id.starts_with("pr:") => format!("PR #{}", &id[3..]),
        _ if id.starts_with("bookmark:") => {
            let key = &id["bookmark:".len()..];
            let title = bookmark(facts, key).and_then(|item| item["title"].as_str()).unwrap_or(key);
            format!("Bookmark: {title}")
        }
        _ if id.starts_with("pair:") => match (&choice.title, choice.pair.clone().or_else(|| pair_of(id))) {
            (Some(title), _) => title.clone(),
            (None, Some(pair)) => pair_names(&pair, None),
            (None, None) => "Two revisions".to_owned(),
        },
        _ if single(choice) => "One revision".to_owned(),
        _ => "Two revisions".to_owned(),
    }
}

/// A pair someone named with only an after: one revision, compared with nothing.
fn single(choice: &Choice) -> bool {
    choice.pair.as_ref().is_some_and(|pair| pair.before.is_none())
}

/// How many commits `HEAD` is ahead of Branch changes' Before: the merge base's count, or a held pair's own.
fn branch_ahead(facts: &Facts, pair: Option<&Pair>) -> Option<u64> {
    match pair.and_then(|pair| pair.before.as_deref()) {
        Some(before) if Some(before) != facts.state.merge_base.as_deref() => super::count(facts.runner, &facts.root, before, "HEAD"),
        _ => facts.ahead,
    }
}

/// What `HEAD` adds on a branch: `3 commits + 1 uncommitted`, `1 commit`, `2 uncommitted`, or `no changes`.
fn branch_detail(facts: &Facts, ahead: Option<u64>) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(ahead) = ahead.filter(|ahead| *ahead > 0) {
        parts.push(counted(i64::try_from(ahead).unwrap_or(i64::MAX), "commit"));
    }
    if facts.state.dirty {
        parts.push(match changes(facts) {
            0 => "uncommitted".to_owned(),
            count => format!("{count} uncommitted"),
        });
    }
    if parts.is_empty() {
        "no changes".to_owned()
    } else {
        parts.join(" + ")
    }
}

/// What a choice adds up to, for a summary of it: what `HEAD` adds on a branch (Branch changes), or how many files are
/// uncommitted (Uncommitted changes, when any are); none for the others.
pub fn size(choice: &Choice, facts: &Facts, pair: Option<&Pair>) -> Option<String> {
    match choice.id.as_str() {
        "branch" => Some(branch_detail(facts, branch_ahead(facts, pair))),
        "uncommitted" => match changes(facts) {
            0 => None,
            count => Some(format!("{} uncommitted", counted(i64::try_from(count).unwrap_or(i64::MAX), "file"))),
        },
        _ => None,
    }
}

/// The working tree as a pair's last side reads in a choice's detail: "your files".
fn with_your_files(names: &str) -> String {
    if names == "working tree" {
        return YOUR_FILES.to_owned();
    }
    match names.strip_suffix("→ working tree") {
        Some(rest) => format!("{rest}→ {YOUR_FILES}"),
        None => names.to_owned(),
    }
}

/// Where Branch changes starts: the default branch while Before is still its tip, else the merge base by its short
/// commit, so the detail doesn't read as a comparison with the default branch as it is today; a held pair's Before
/// that is neither, as its side is named.
fn branch_before(facts: &Facts, pair: Option<&Pair>, names: Names) -> String {
    let default = facts.state.default_branch.as_deref().unwrap_or("the default branch");
    let Some(before) = pair.and_then(|pair| pair.before.as_deref()) else {
        return default.to_owned();
    };
    if facts.base_commit.as_deref().is_none_or(|tip| tip == before) {
        return default.to_owned();
    }
    if Some(before) == facts.state.merge_base.as_deref() {
        return format!("merge base with {default} ({})", short_ref(before));
    }
    names.and_then(|(named, _)| named).map_or_else(|| short_ref(before), str::to_owned)
}

/// What a choice adds to its name: its span with real ref names, then its size. `your files as they are now`,
/// `last commit → your files · 1 file`, `main → your files · 3 commits + 1 uncommitted`, `#12 Fix login · main →
/// fix-login`, or the revisions a pair compares.
pub fn detail(choice: &Choice, facts: &Facts, pair: Option<&Pair>, names: Names) -> String {
    let id = choice.id.as_str();
    match id {
        "now" => format!("{YOUR_FILES} as they are now"),
        "uncommitted" => {
            let size = match (changes(facts), facts.state.dirty) {
                (0, true) => "uncommitted".to_owned(),
                (0, false) => "no edits".to_owned(),
                (count, _) => counted(i64::try_from(count).unwrap_or(i64::MAX), "file"),
            };
            format!("last commit → {YOUR_FILES} · {size}")
        }
        "branch" => format!(
            "{} → {YOUR_FILES} · {}",
            branch_before(facts, pair, names),
            branch_detail(facts, branch_ahead(facts, pair))
        ),
        "last-commit" => "previous commit → last commit".to_owned(),
        _ if id.starts_with("pr:") => {
            let title = choice.title.clone().unwrap_or_else(|| format!("#{}", &id[3..]));
            match pair {
                Some(pair) => format!("{title} · {}", pair_names(pair, names).replace("working tree", YOUR_FILES)),
                None => title,
            }
        }
        // A pair named by its revisions needs no detail; a titled one (a commit subject) shows them.
        _ if id.starts_with("pair:") && choice.title.is_none() => String::new(),
        _ => pair.map(|pair| with_your_files(&pair_names(pair, names))).unwrap_or_default(),
    }
}

/// The codicon for a choice.
pub fn icon(choice: &Choice) -> &'static str {
    let id = choice.id.as_str();
    match id {
        "now" => "eye",
        "uncommitted" => "edit",
        "branch" => "git-branch",
        "last-commit" => "git-commit",
        "release" => "tag",
        _ if id.starts_with("pr:") => "git-pull-request",
        _ if id.starts_with("bookmark:") => "bookmark",
        _ if id.starts_with("pair:") => "git-commit",
        _ => "git-compare",
    }
}

/// What a choice is for, in a sentence.
pub fn meaning(choice: &Choice, facts: &Facts) -> String {
    let id = choice.id.as_str();
    match id {
        "now" => "Each projection of your files as they are now, with nothing compared.".to_owned(),
        "uncommitted" => "What your uncommitted edits change: the last commit compared with your files.".to_owned(),
        "branch" => format!(
            "What your branch changes: where it left {} compared with your files, its commits and your uncommitted edits.",
            facts.state.default_branch.as_deref().unwrap_or("the default branch")
        ),
        "last-commit" => "What the last commit changed: the commit before it compared with it.".to_owned(),
        "release" => "Everything since the tag: the tag compared with the last commit.".to_owned(),
        _ if id.starts_with("pr:") => "An open pull request: where it left its base compared with its head, locally.".to_owned(),
        _ if id.starts_with("bookmark:") => "A comparison saved in .projections-bookmarks.json.".to_owned(),
        _ if id.starts_with("pair:") => "A recent commit: the commit before it compared with it.".to_owned(),
        _ if single(choice) => "One revision you chose, with nothing compared.".to_owned(),
        _ => "Two revisions you chose: a Before compared with an After.".to_owned(),
    }
}

/// A choice's short fact, which fits a narrow side bar: `1 file`, `3 commits`, a short commit, `a1b2c3d → e4f5a6b`,
/// `unavailable`, or nothing.
pub fn fact(choice: &Choice, facts: &Facts, pair: Option<&Pair>) -> String {
    let Some(pair) = pair else {
        return "unavailable".to_owned();
    };
    let files = || match changes(facts) {
        0 => String::new(),
        count => counted(i64::try_from(count).unwrap_or(i64::MAX), "file"),
    };
    let id = choice.id.as_str();
    match id {
        "uncommitted" => files(),
        "branch" => match branch_ahead(facts, Some(pair)).filter(|ahead| *ahead > 0) {
            Some(ahead) => counted(i64::try_from(ahead).unwrap_or(i64::MAX), "commit"),
            None => files(),
        },
        "last-commit" => facts.state.head.as_deref().map(fact_ref).unwrap_or_default(),
        _ if id.starts_with("bookmark:") => match (&pair.before, pair.after.as_str()) {
            (Some(before), WORKING_TREE) => fact_ref(before),
            _ => fact_ref(&pair.after),
        },
        _ if id == "custom" || id.starts_with("pair:") => match &pair.before {
            Some(before) => format!("{} → {}", fact_ref(before), fact_ref(&pair.after)),
            None => fact_ref(&pair.after),
        },
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_working_tree_reads_as_your_files_at_a_pairs_end() {
        assert_eq!(with_your_files("working tree"), "your files");
        assert_eq!(with_your_files("main → working tree"), "main → your files");
        assert_eq!(with_your_files("working tree → main"), "working tree → main");
    }
}
