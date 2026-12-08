//! The branch rule: a merge commit is a bot's when the branch it merged is one a bot opens its pull requests from
//! ([`BOT_BRANCHES`]), as the merge commit's subject names it ([`merged_branch`]). A bot's pull request stays the
//! bot's when a maintainer updates its branch (merging the base branch in, or committing a fix), which makes the
//! branch's head commit, and so the [author rule](super::authors), theirs; the branch's name doesn't change. It reads
//! only the subject, so it needs no network and no other commit.

/// The branch name prefixes bots open their pull requests from: Dependabot's `dependabot/<ecosystem>/<dependency>`
/// and Renovate's `renovate/<dependency>` (its default `branchPrefix`). This is the one list; the documentation
/// points here.
pub const BOT_BRANCHES: &[&str] = &["dependabot/", "renovate/"];

/// The branch rule: whether the change is a merge commit of a bot's branch.
pub(super) fn made_by_bot(evidence: &super::Evidence) -> bool {
    evidence.merge && merged_branch(evidence.subject).is_some_and(bot_branch)
}

/// Whether a bot opens its pull requests from `branch`: it is named under one of [`BOT_BRANCHES`].
fn bot_branch(branch: &str) -> bool {
    BOT_BRANCHES
        .iter()
        .any(|prefix| branch.strip_prefix(prefix).is_some_and(|rest| !rest.is_empty()))
}

/// The branch a merge commit's subject says it merged, in the subjects Git and GitHub write:
///
/// - `Merge pull request #123 from <owner>/<branch>` (GitHub), from the owner of the repository the branch is in;
/// - `Merge branch '<branch>'`, perhaps followed by ` of <repository>` or ` into <branch>` (Git, GitLab);
/// - `Merge remote-tracking branch '<remote>/<branch>'` (Git), without the remote.
///
/// `None` for any other subject, such as a merge titled in words.
fn merged_branch(subject: &str) -> Option<&str> {
    let subject = subject.trim();
    if let Some(rest) = subject.strip_prefix("Merge pull request #") {
        let (_, head) = rest.split_once(" from ")?;
        let (_, branch) = head.split_once('/')?;
        return Some(branch.trim()).filter(|branch| !branch.is_empty());
    }
    let quoted = |prefix: &str| {
        subject
            .strip_prefix(prefix)
            .and_then(|rest| rest.split_once('\''))
            .map(|(branch, _)| branch)
    };
    if let Some(branch) = quoted("Merge branch '") {
        return Some(branch).filter(|branch| !branch.is_empty());
    }
    let (_, branch) = quoted("Merge remote-tracking branch '")?.split_once('/')?;
    Some(branch).filter(|branch| !branch.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_merged_branch_is_read_from_the_subjects_git_and_github_write() {
        let cases = [
            (
                "Merge pull request #959 from octo-org/dependabot/nuget/src/Web/Azure.Identity-1.11.4",
                Some("dependabot/nuget/src/Web/Azure.Identity-1.11.4"),
            ),
            ("Merge pull request #12 from someone/fix/login", Some("fix/login")),
            ("Merge branch 'renovate/serde-1.x'", Some("renovate/serde-1.x")),
            (
                "Merge branch 'dependabot/npm_and_yarn/lodash-4.17.21' into 'main'",
                Some("dependabot/npm_and_yarn/lodash-4.17.21"),
            ),
            ("Merge branch 'main' of https://example.com/repo", Some("main")),
            (
                "Merge remote-tracking branch 'origin/dependabot/cargo/serde-1.0.200'",
                Some("dependabot/cargo/serde-1.0.200"),
            ),
            ("Merge remote-tracking branch 'upstream/pull/123'", Some("pull/123")),
            // A pull request merged with no branch named, or titled in words, says none.
            ("Merge pull request #12", None),
            ("Merge the release train", None),
            ("Bump serde from 1.0.199 to 1.0.200 (#45)", None),
        ];
        for (subject, branch) in cases {
            assert_eq!(merged_branch(subject), branch, "{subject}");
        }
    }

    #[test]
    fn bots_open_their_pull_requests_from_their_own_branches() {
        assert!(bot_branch("dependabot/nuget/src/Web/Azure.Identity-1.11.4"));
        assert!(bot_branch("renovate/serde-1.x"));
        // A branch only named like a bot's, or the prefix alone, isn't.
        assert!(!bot_branch("dependabot"));
        assert!(!bot_branch("dependabot/"));
        assert!(!bot_branch("feature/renovate/serde"));
        assert!(!bot_branch("renovate-config"));
    }
}
