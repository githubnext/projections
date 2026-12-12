//! The author rule: a bot is known by its name or email. GitHub Apps carry the
//! `[bot]` suffix (`renovate[bot]`, `dependabot[bot]`, `github-actions[bot]`);
//! [`BOT_AUTHORS`] lists the bots that commit under plain names.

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

/// A commit's author or committer, as Git records them.
#[derive(Clone, Copy, Debug)]
pub(in crate::sweep) struct Person<'a> {
    pub name: &'a str,
    pub email: &'a str,
}

impl Person<'_> {
    /// Whether this person is a bot ([`is_bot`]).
    pub fn is_bot(self) -> bool {
        is_bot(self.name, self.email)
    }
}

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

/// The author rule: whether the change's maker is a bot ([`Evidence::maker`]), or, for a squash or rebase merge (a
/// commit), its committer is.
pub(super) fn made_by_bot(evidence: &super::Evidence) -> bool {
    evidence.maker().is_bot() || (!evidence.merge && evidence.committer.is_bot())
}

/// Each commit's author name and email; none when Git can't say. The commits go on standard input, so a sweep's
/// whole pool of merges fits.
pub(in crate::sweep) fn authors(runner: &Runner, root: &Path, commits: &[&str]) -> HashMap<String, (String, String)> {
    if commits.is_empty() {
        return HashMap::new();
    }
    let input: String = commits.iter().map(|commit| format!("{commit}\n")).collect();
    let args = ["log", "-z", "--stdin", "--no-walk=unsorted", "--format=%H%x09%an%x09%ae"];
    let Ok(listed) = runner.git(root, &args, Some(input.as_bytes()), 64 * 1024 * 1024) else {
        return HashMap::new();
    };
    String::from_utf8_lossy(&listed)
        .split('\0')
        .filter_map(|record| {
            let mut parts = record.trim_start_matches('\n').splitn(3, '\t');
            let (commit, name, email) = (parts.next()?, parts.next()?, parts.next()?);
            Some((commit.to_owned(), (name.to_owned(), email.trim_end().to_owned())))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::is_bot;

    #[test]
    fn bots_are_told_by_name_or_email() {
        assert!(is_bot("renovate[bot]", "29139614+renovate[bot]@users.noreply.github.com"));
        assert!(is_bot("dependabot[bot]", "49699333+dependabot[bot]@users.noreply.github.com"));
        assert!(is_bot(
            "github-actions[bot]",
            "41898282+github-actions[bot]@users.noreply.github.com"
        ));
        assert!(is_bot("Renovate Bot", "bot@renovateapp.com"));
        assert!(is_bot("semantic-release-bot", "semantic-release-bot@martynus.net"));
        assert!(is_bot("Release", "release-please@example.com"));
        // GitHub committing a squash merge, and people, aren't.
        assert!(!is_bot("GitHub", "noreply@github.com"));
        assert!(!is_bot("Claire", "claire@example.com"));
        assert!(!is_bot("Robert", "bot.robert@example.com"));
    }
}
