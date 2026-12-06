//! A sweep's `--since` window: what it means, which of its changes are swept, and how many it held.

use super::{
    Change, MAX_LAST,
    log::{LOG_FORMAT, parse_log},
};
use crate::runtime::Runner;
use anyhow::{Context, Result};
use std::path::Path;

/// The Git date for `--since`: a date as it is (`2026-11-01`, `2026-11-01T12:00:00Z`), or a duration back from now
/// (`6h`, `30d`, `2w`, `3m` for months, `1y`, or the words: `30 days`).
pub fn since(text: &str) -> Result<String> {
    let text = text.trim();
    let date = regex::Regex::new(r"^\d{4}-\d{2}-\d{2}([T ][0-9:.]+(Z|[+-]\d{2}:?\d{2})?)?$").expect("date pattern");
    if date.is_match(text) {
        return Ok(text.to_owned());
    }
    let duration = regex::Regex::new(r"^(\d+)\s*(h|hours?|d|days?|w|weeks?|m|months?|y|years?)$").expect("duration pattern");
    let lower = text.to_ascii_lowercase();
    let captures = duration
        .captures(&lower)
        .with_context(|| format!("--since takes a date (2026-11-01) or a duration (6h, 30d, 2w, 3m, 1y), not {text:?}"))?;
    let unit = match &captures[2][..1] {
        "h" => "hours",
        "d" => "days",
        "w" => "weeks",
        "m" => "months",
        _ => "years",
    };
    Ok(format!("{}.{unit}.ago", &captures[1]))
}

/// A `--since` window, resolved once to the commit time it starts at, so every command that reads it (a sweep, and
/// `adopt` after it) means the same changes however much later it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Window {
    /// As given: `30d`, `2026-11-01`.
    pub given: String,
    /// Where it starts, in Unix seconds: commits from then on are in it.
    pub start: i64,
}

impl Window {
    /// Resolves `given` (a date or a duration back from now, see [`since`]) as Git reads it, now.
    pub fn resolve(runner: &Runner, root: &Path, given: &str) -> Result<Self> {
        let date = since(given)?;
        let parsed = runner.git_text(root, &["rev-parse", &format!("--since={date}")])?;
        let start = parsed
            .trim()
            .strip_prefix("--max-age=")
            .and_then(|seconds| seconds.parse::<i64>().ok())
            .with_context(|| format!("Git couldn't read --since {given}"))?;
        Ok(Self {
            given: given.trim().to_owned(),
            start,
        })
    }

    /// Where it starts, in words: `2026-11-05T22:58:02Z (--since 30d)`.
    pub fn describe(&self) -> String {
        format!("{} (--since {})", crate::runtime::utc(self.start), self.given)
    }
}

/// `last` of `changes` (newest first) spaced evenly from the newest to the oldest, all of them when there are no more.
pub fn spread<T>(changes: Vec<T>, last: usize) -> Vec<T> {
    let last = last.clamp(1, MAX_LAST);
    if changes.len() <= last {
        return changes;
    }
    if last == 1 {
        return changes.into_iter().take(1).collect();
    }
    let span = changes.len() - 1;
    let picked: std::collections::BTreeSet<usize> = (0..last).map(|index| (index * span + (last - 1) / 2) / (last - 1)).collect();
    changes
        .into_iter()
        .enumerate()
        .filter(|(index, _)| picked.contains(index))
        .map(|(_, change)| change)
        .collect()
}

/// The changes a window holds: the first-parent commits since it starts, newest first, merges and squashes alike.
/// Hashes only, so a window of any size stays small.
fn window(runner: &Runner, root: &Path, since: &Window) -> Result<Vec<String>> {
    let after = format!("--max-age={}", since.start);
    let text = runner.git_text(root, &["rev-list", "--first-parent", "--parents", after.as_str(), "HEAD"])?;
    Ok(text
        .lines()
        .filter_map(|line| {
            let mut hashes = line.split(' ');
            let commit = hashes.next().filter(|commit| !commit.is_empty())?;
            // A root commit (or a shallow clone's first) has no parent to compare with.
            hashes.next().is_some().then(|| commit.to_owned())
        })
        .collect())
}

/// `last` changes spaced evenly across the window `since`, chosen from their hashes, then read in full.
pub(super) fn changes(runner: &Runner, root: &Path, last: usize, since: &Window) -> Result<Vec<Change>> {
    let commits = window(runner, root, since)?;
    read(runner, root, &spread(commits, last))
}

/// The changes into `commits`, in their order, each compared with its first parent.
pub(super) fn read(runner: &Runner, root: &Path, commits: &[String]) -> Result<Vec<Change>> {
    if commits.is_empty() {
        return Ok(vec![]);
    }
    let mut args = vec!["log", "-z", "--no-walk=unsorted", LOG_FORMAT];
    args.extend(commits.iter().map(String::as_str));
    Ok(parse_log(runner, root, &runner.git_text(root, &args)?))
}

/// How many changes a `--since` window holds and where it starts, for the note that says how sparsely it was swept.
pub fn window_note(runner: &Runner, root: &Path, since: &Window, swept: usize) -> Option<String> {
    let total = window(runner, root, since).ok()?.len();
    let changes = |count: usize| if count == 1 { "change" } else { "changes" };
    Some(if total > swept {
        format!(
            "Swept {swept} {} spread across the {total} since {}",
            changes(swept),
            since.describe()
        )
    } else {
        format!("Swept all {total} {} since {}", changes(total), since.describe())
    })
}

/// `count` changes swept from the window `since`, in words: `the 20 changes sampled from the 1975 since
/// 2026-11-06T00:00:00Z (--since 30d)`, or `the 5 changes since …` when those are all it holds.
pub(super) fn span(runner: &Runner, root: &Path, since: &Window, count: usize) -> String {
    let changes = if count == 1 { "change" } else { "changes" };
    match window(runner, root, since) {
        Ok(commits) if commits.len() > count => {
            format!(
                "the {count} {changes} sampled from the {} since {}",
                commits.len(),
                since.describe()
            )
        }
        _ => format!("the {count} {changes} since {}", since.describe()),
    }
}

/// A shallow clone's history stops early, so a window may reach past it: what to do about it.
pub fn shallow_window_note(runner: &Runner, root: &Path) -> Option<String> {
    let shallow = runner.git_text(root, &["rev-parse", "--is-shallow-repository"]).ok()?;
    (shallow.trim() == "true").then(|| {
        "This is a shallow clone (--depth), so the --since window may be missing history. \
         Fetch the full history with `git fetch --unshallow` to sweep it all"
            .to_owned()
    })
}
