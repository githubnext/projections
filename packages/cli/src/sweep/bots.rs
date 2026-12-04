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
