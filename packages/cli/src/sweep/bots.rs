//! Which changes bots made. A sweep still extracts and compares them, but a
//! bot change counts for less when a projection is ranked (see
//! [`super::signal`]): dependency bumps, translation syncs and release-notes
//! commits rarely show what a long-time maintainer would recognize as their
//! codebase's own work.
//!
//! A change is a bot change when its author is a bot: for a squash or rebase
//! merge (a commit), its author or its committer; for a merge commit, the
//! author of the pull request it merged (the merged branch's head commit), not
//! whoever merged it.

use crate::runtime::Runner;
use std::{collections::HashMap, path::Path};

/// Authors that are bots, by name or by email (compared without regard to
/// case), besides any whose name or email carries GitHub's `[bot]` suffix
/// (`renovate[bot]`, `dependabot[bot]`, `github-actions[bot]`,
/// `changeset-bot[bot]`): Renovate and Dependabot as they commit when they
/// aren't GitHub Apps, and the common release-notes and changeset bots.
/// This is the one list; the documentation points here.
pub const BOT_AUTHORS: &[&str] = &[
    "renovate",
    "renovate bot",
    "renovate-bot",
    "renovatebot",
    "bot@renovateapp.com",
    "dependabot",
    "dependabot-preview",
    "support@dependabot.com",
    "changeset-bot",
    "changesets-bot",
    "release-please",
    "release-please-bot",
    "release-drafter",
    "semantic-release-bot",
    "semantic-release-bot@martynus.net",
    "goreleaserbot",
    "bot@goreleaser.com",
];

/// Whether an author (or committer), by name and email, is a bot.
pub fn is_bot(name: &str, email: &str) -> bool {
    let (name, email) = (name.trim().to_ascii_lowercase(), email.trim().to_ascii_lowercase());
    if name.ends_with("[bot]") || email.contains("[bot]@") {
        return true;
    }
    BOT_AUTHORS
        .iter()
        .any(|bot| *bot == name || *bot == email || email.split_once('@').is_some_and(|(local, _)| local == *bot))
}

/// Who made a change, and whether a bot did: the author of the pull request a merge merged when Git knows it
/// (`merged`, from [`authors`]), else the commit's author, or for a commit that isn't a merge (a squash or rebase
/// merge) its author or its committer; a merge's committer is whoever merged it. `people` is the commit's author name
/// and email, then its committer's.
pub(super) fn author(merged: Option<&(String, String)>, merge: bool, people: &[&str]) -> (String, bool) {
    if let Some((name, email)) = merged {
        return (name.clone(), is_bot(name, email));
    }
    let committer = !merge && is_bot(people[2], people[3]);
    (people[0].to_owned(), is_bot(people[0], people[1]) || committer)
}

/// Each commit's author name and email; none when Git can't say.
pub(super) fn authors(runner: &Runner, root: &Path, commits: &[&str]) -> HashMap<String, (String, String)> {
    if commits.is_empty() {
        return HashMap::new();
    }
    let mut args = vec!["log", "-z", "--no-walk=unsorted", "--format=%H%x09%an%x09%ae"];
    args.extend(commits);
    let Ok(text) = runner.git_text(root, &args) else {
        return HashMap::new();
    };
    text.split('\0')
        .filter_map(|record| {
            let mut parts = record.trim_start_matches('\n').splitn(3, '\t');
            let (commit, name, email) = (parts.next()?, parts.next()?, parts.next()?);
            Some((commit.to_owned(), (name.to_owned(), email.trim_end().to_owned())))
        })
        .collect()
}

/// How many of a sweep's changes bots made, when any did: `7 of 20 changes were bot updates`, and what that means
/// for the ranking.
pub fn note(bots: usize, changes: usize) -> Option<String> {
    (bots > 0).then(|| {
        format!(
            "{bots} of {changes} change{} {} bot update{} (Renovate, Dependabot, release bots), which count a quarter as much as other changes when ranking",
            if changes == 1 { "" } else { "s" },
            if bots == 1 { "was a" } else { "were" },
            if bots == 1 { "" } else { "s" },
        )
    })
}
