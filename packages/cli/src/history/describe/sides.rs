//! One side of a pair named for people: the branch or tag at the commit,
//! `HEAD`'s branch, the working tree with its uncommitted files, or the merge
//! base with the default branch, then the commit's subject and age.

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use super::Facts;
use crate::history::WORKING_TREE;

/// The length of a commit as a side's name shows it.
const SHORT_COMMIT: usize = 8;
/// The length of a full commit hash.
const FULL_COMMIT: usize = 40;
/// The length of a full commit hash in a SHA-256 repository.
const FULL_COMMIT_SHA256: usize = 64;
/// Seconds in a minute, an hour and a day.
const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;
/// Minutes in an hour and hours in a day, below which an age says minutes or hours.
const MINUTES_AS_MINUTES: i64 = 60;
const HOURS_AS_HOURS: i64 = 24;
/// Below this many days an age says days, then weeks, then months, then years.
const DAYS_AS_DAYS: i64 = 14;
const DAYS_AS_WEEKS: i64 = 60;
const DAYS_AS_MONTHS: i64 = 365;
const DAYS_IN_WEEK: i64 = 7;
const DAYS_IN_MONTH: i64 = 30;
const DAYS_IN_YEAR: i64 = 365;

/// What Git says about a commit side.
#[derive(Clone, Debug, Default)]
pub(super) struct Commit {
    pub commit: String,
    pub subject: String,
    /// ISO 8601 committer date, and the same as Unix seconds.
    pub date: String,
    pub time: i64,
}

/// A side as people read it.
#[derive(Clone, Debug)]
pub struct Side {
    pub reference: String,
    /// `working-tree`, `branch`, `tag`, `merge-base` or `commit`.
    pub kind: &'static str,
    /// `main`, `v1.0`, `Working tree`, `merge base with main`, or a short commit when nothing names it.
    pub name: String,
    pub commit: Option<String>,
    pub subject: Option<String>,
    pub date: Option<String>,
    pub age: Option<String>,
    /// For the working tree: `1 changed, 1 untracked`, or `no uncommitted changes`.
    pub changes: Option<String>,
}

impl Side {
    /// The rest after the name: `"Add auth package" · 2 days ago`, or `1 untracked`.
    pub fn detail(&self) -> String {
        if self.kind == "working-tree" {
            return self.changes.clone().unwrap_or_default();
        }
        let mut parts: Vec<String> = Vec::new();
        if let Some(subject) = &self.subject {
            parts.push(format!("\"{subject}\""));
        }
        if let Some(age) = &self.age {
            parts.push(age.clone());
        }
        parts.join(" · ")
    }

    /// `main · "Add auth package" · 2 days ago`, or `Working tree · 1 untracked`.
    pub fn text(&self) -> String {
        let detail = self.detail();
        if detail.is_empty() {
            self.name.clone()
        } else {
            format!("{} · {detail}", self.name)
        }
    }

    pub fn icon(&self) -> &'static str {
        match self.kind {
            "working-tree" => "edit",
            "branch" => "git-branch",
            "tag" => "tag",
            "merge-base" => "git-merge",
            _ => "git-commit",
        }
    }

    /// The side as the description lists it: its ref, name, detail, icon and title, and its facts.
    pub fn json(&self) -> Value {
        let title = std::iter::once(self.text())
            .chain(self.commit.clone())
            .collect::<Vec<_>>()
            .join("\n");
        json!({
            "ref": self.reference,
            "kind": self.kind,
            "name": self.name,
            "detail": self.detail(),
            "text": self.text(),
            "icon": self.icon(),
            "title": title,
            "commit": self.commit,
            "subject": self.subject,
            "date": self.date,
        })
    }
}

/// A commit's facts, or none for a ref that names none here.
pub(super) fn commit(facts: &Facts, reference: &str) -> Option<Commit> {
    let record = facts
        .runner
        .git_text(
            &facts.root,
            &[
                "log",
                "-1",
                "--format=%H%x00%s%x00%cI%x00%ct",
                "--end-of-options",
                &format!("{reference}^{{commit}}"),
                "--",
            ],
        )
        .ok()?;
    let mut fields = record.trim().split('\0');
    let commit = fields.next().filter(|commit| !commit.is_empty())?.to_owned();
    let subject = fields.next().unwrap_or_default().to_owned();
    let date = fields.next().unwrap_or_default().to_owned();
    let time = fields.next().and_then(|time| time.parse().ok()).unwrap_or_default();
    // A merge is named by the change it brings, as a sweep names it, not by "Merge branch …".
    let subject = crate::sweep::merge_title(facts.runner, &facts.root, &commit).unwrap_or(subject);
    Some(Commit {
        commit,
        subject,
        date,
        time,
    })
}

/// A commit as a side's name shows it.
pub fn short(commit: &str) -> String {
    commit.chars().take(SHORT_COMMIT).collect()
}

/// Whether `reference` is a full commit hash, from a SHA-1 or a SHA-256 repository.
pub fn full_commit(reference: &str) -> bool {
    [FULL_COMMIT, FULL_COMMIT_SHA256].contains(&reference.len())
        && reference.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX))
}

/// `3 files`, `1 commit`: a count and its noun, whose plural adds `s`.
pub fn counted(count: impl Into<i64>, word: &str) -> String {
    let count = count.into();
    format!("{count} {word}{}", if count == 1 { "" } else { "s" })
}

/// "just now", "5 minutes ago", "yesterday", "2 days ago", "3 weeks ago", "4 months ago", "2 years ago".
pub fn relative_age(time: i64, now: i64) -> String {
    let rounded = |value: i64, unit: i64| (value + unit / 2) / unit;
    let seconds = (now - time).max(0);
    if seconds < MINUTE {
        return "just now".to_owned();
    }
    let minutes = rounded(seconds, MINUTE);
    if minutes < MINUTES_AS_MINUTES {
        return format!("{} ago", counted(minutes, "minute"));
    }
    let hours = rounded(seconds, HOUR);
    if hours < HOURS_AS_HOURS {
        return format!("{} ago", counted(hours, "hour"));
    }
    let days = rounded(seconds, DAY);
    match days {
        1 => "yesterday".to_owned(),
        _ if days < DAYS_AS_DAYS => format!("{days} days ago"),
        _ if days < DAYS_AS_WEEKS => format!("{} weeks ago", rounded(days, DAYS_IN_WEEK)),
        _ if days < DAYS_AS_MONTHS => format!("{} months ago", rounded(days, DAYS_IN_MONTH)),
        _ => format!("{} ago", counted(rounded(days, DAYS_IN_YEAR), "year")),
    }
}

/// The working tree's uncommitted files in words.
pub(super) fn changes_text(changed: u64, untracked: u64) -> String {
    let parts: Vec<String> = [(changed, "changed"), (untracked, "untracked")]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, word)| format!("{count} {word}"))
        .collect();
    if parts.is_empty() {
        "no uncommitted changes".to_owned()
    } else {
        parts.join(", ")
    }
}

/// Names one side of a pair.
pub(super) fn side(facts: &Facts, reference: &str) -> Side {
    if reference == WORKING_TREE {
        return Side {
            reference: reference.to_owned(),
            kind: "working-tree",
            name: "Working tree".to_owned(),
            commit: None,
            subject: None,
            date: None,
            age: None,
            changes: Some(changes_text(facts.state.changed, facts.state.untracked)),
        };
    }
    let found = commit(facts, reference);
    let named = |kind: &'static str, name: String| Side {
        reference: reference.to_owned(),
        kind,
        name,
        commit: found.as_ref().map(|found| found.commit.clone()),
        subject: found
            .as_ref()
            .map(|found| found.subject.clone())
            .filter(|subject| !subject.is_empty()),
        date: found.as_ref().map(|found| found.date.clone()).filter(|date| !date.is_empty()),
        age: found
            .as_ref()
            .filter(|found| found.time > 0)
            .map(|found| relative_age(found.time, now())),
        changes: None,
    };
    let stripped = reference
        .strip_prefix("refs/heads/")
        .or_else(|| reference.strip_prefix("refs/tags/"))
        .unwrap_or(reference);
    let listed = |list: &str, name: &str| facts.pairs[list].as_array().into_iter().flatten().any(|item| item["name"] == name);
    if listed("branches", stripped) {
        return named("branch", stripped.to_owned());
    }
    if listed("tags", stripped) {
        return named("tag", stripped.to_owned());
    }
    if stripped == "HEAD"
        && let Some(branch) = &facts.state.branch
    {
        return named("branch", branch.clone());
    }
    let commit = found
        .as_ref()
        .map(|found| found.commit.clone())
        .or_else(|| full_commit(stripped).then(|| stripped.to_owned()));
    let Some(commit) = commit else {
        return named("commit", stripped.to_owned());
    };
    // The branch at the commit (the current one, then the default, then any), then a tag, then the merge base.
    let mut at: Vec<&Value> = facts.pairs["branches"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|branch| branch["commit"] == commit.as_str())
        .collect();
    at.sort_by_key(|branch| branch["name"].as_str().unwrap_or_default().to_owned());
    let branch = at
        .iter()
        .find(|branch| branch["current"] == true)
        .or_else(|| {
            at.iter()
                .find(|branch| branch["name"].as_str() == facts.state.default_branch.as_deref())
        })
        .or_else(|| at.first());
    if let Some(name) = branch.and_then(|branch| branch["name"].as_str()) {
        return named("branch", name.to_owned());
    }
    if let Some(name) = facts.pairs["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|tag| tag["commit"] == commit.as_str())
        .and_then(|tag| tag["name"].as_str())
    {
        return named("tag", name.to_owned());
    }
    if facts.state.merge_base.as_deref() == Some(commit.as_str()) {
        let default = facts.state.default_branch.as_deref().unwrap_or("the default branch");
        return named("merge-base", format!("merge base with {default}"));
    }
    named("commit", short(&commit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ages_read_as_people_say_them() {
        let now = 1_000_000_000;
        assert_eq!(relative_age(now - 5, now), "just now");
        assert_eq!(relative_age(now - 5 * MINUTE, now), "5 minutes ago");
        assert_eq!(relative_age(now - HOUR, now), "1 hour ago");
        assert_eq!(relative_age(now - DAY, now), "yesterday");
        assert_eq!(relative_age(now - 2 * DAY, now), "2 days ago");
        assert_eq!(relative_age(now - 21 * DAY, now), "3 weeks ago");
        assert_eq!(relative_age(now - 120 * DAY, now), "4 months ago");
        assert_eq!(relative_age(now - 800 * DAY, now), "2 years ago");
        assert_eq!(relative_age(now + 10, now), "just now", "a clock behind the commit");
    }

    #[test]
    fn uncommitted_files_are_counted_in_words() {
        assert_eq!(changes_text(1, 1), "1 changed, 1 untracked");
        assert_eq!(changes_text(0, 2), "2 untracked");
        assert_eq!(changes_text(0, 0), "no uncommitted changes");
    }
}
