//! Which changes bots made. A sweep still extracts and compares them, but a
//! bot change counts for less when a projection is ranked (see
//! [`super::signal`]): dependency bumps, translation syncs and release-notes
//! commits rarely show what a long-time maintainer would recognize as their
//! codebase's own work.
//!
//! [`attribute`] decides from what Git says about a change ([`Evidence`]) who
//! made it and whether a bot did. A change is a bot's when any of [`RULES`]
//! says so:
//!
//! - [`authors`]: its author is a bot. For a squash or rebase merge (a
//!   commit), that is its author or its committer; for a merge commit, the
//!   author of the pull request it merged (the merged branch's head commit),
//!   not whoever merged it.

mod authors;

pub use authors::{BOT_AUTHORS, is_bot};
pub(super) use authors::{Person, authors};

/// What Git says about one change, for [`attribute`].
#[derive(Clone, Copy, Debug)]
pub(super) struct Evidence<'a> {
    /// Whether it is a merge commit, rather than a squash or rebase merge.
    pub merge: bool,
    /// For a merge commit, the author of the merged branch's head commit, when Git knows it.
    pub merged: Option<Person<'a>>,
    pub author: Person<'a>,
    pub committer: Person<'a>,
}

impl<'a> Evidence<'a> {
    /// Who made the change: the author of the pull request a merge commit merged when Git knows it, else the
    /// commit's author. A merge commit's committer is whoever merged it.
    fn maker(&self) -> Person<'a> {
        self.merged.unwrap_or(self.author)
    }
}

/// Who made a change, and whether a bot did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Attribution {
    pub author: String,
    pub bot: bool,
}

/// A rule that says whether a bot made a change.
type Rule = fn(&Evidence) -> bool;

/// The rules [`attribute`] applies, as the module documentation lists them.
const RULES: &[Rule] = &[authors::made_by_bot];

/// Who made the change `evidence` describes, and whether a bot did by any of [`RULES`].
pub(super) fn attribute(evidence: &Evidence) -> Attribution {
    Attribution {
        author: evidence.maker().name.to_owned(),
        bot: RULES.iter().any(|rule| rule(evidence)),
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    const PERSON: Person = Person {
        name: "Claire",
        email: "claire@example.com",
    };
    const BOT: Person = Person {
        name: "dependabot[bot]",
        email: "49699333+dependabot[bot]@users.noreply.github.com",
    };

    fn evidence(merge: bool, merged: Option<Person<'static>>, author: Person<'static>, committer: Person<'static>) -> Evidence<'static> {
        Evidence {
            merge,
            merged,
            author,
            committer,
        }
    }

    #[test]
    fn a_merge_commit_is_its_pull_requests_authors() {
        // Merged by a person, the bot's pull request is still the bot's; and the other way round.
        let found = attribute(&evidence(true, Some(BOT), PERSON, PERSON));
        assert_eq!(
            found,
            Attribution {
                author: BOT.name.into(),
                bot: true
            }
        );
        assert!(!attribute(&evidence(true, Some(PERSON), BOT, BOT)).bot);
        // Unknown, the merge commit's author stands in; its committer only merged it.
        assert!(attribute(&evidence(true, None, BOT, PERSON)).bot);
        assert!(!attribute(&evidence(true, None, PERSON, BOT)).bot);
    }

    #[test]
    fn a_squash_or_rebase_merge_is_a_bots_by_its_author_or_committer() {
        assert_eq!(
            attribute(&evidence(false, None, PERSON, BOT)),
            Attribution {
                author: PERSON.name.into(),
                bot: true
            }
        );
        assert!(attribute(&evidence(false, None, BOT, PERSON)).bot);
        assert!(!attribute(&evidence(false, None, PERSON, PERSON)).bot);
    }
}
