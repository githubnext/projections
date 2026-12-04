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

/// The first-parent commits since `since`, newest first, each with whether it is a merge: hashes only, so a window of
/// any size stays small.
fn listed(runner: &Runner, root: &Path, since: &str) -> Result<Vec<(String, bool)>> {
    let after = format!("--since={since}");
    let text = runner.git_text(root, &["rev-list", "--first-parent", "--parents", after.as_str(), "HEAD"])?;
    Ok(text
        .lines()
        .filter_map(|line| {
            let mut hashes = line.split(' ');
            let commit = hashes.next().filter(|commit| !commit.is_empty())?;
            // A root commit (or a shallow clone's first) has no parent to compare with.
            let parents = hashes.count();
            (parents > 0).then(|| (commit.to_owned(), parents > 1))
        })
        .collect())
}

/// The changes a window holds, by the sweep's rule: its merges when they are at least half of its first-parent
/// commits, else all of them.
fn window(runner: &Runner, root: &Path, since: &str) -> Result<Vec<String>> {
    let all = listed(runner, root, since)?;
    let merges = all.iter().filter(|(_, merge)| *merge).count();
    let dominate = merges > 0 && merges * 2 >= all.len();
    Ok(all
        .into_iter()
        .filter(|(_, merge)| !dominate || *merge)
        .map(|(commit, _)| commit)
        .collect())
}

/// `last` changes spaced evenly across the window since `since`, chosen from their hashes, then read in full.
pub(super) fn changes(runner: &Runner, root: &Path, last: usize, since: &str) -> Result<Vec<Change>> {
    let commits = window(runner, root, since)?;
    let picked = spread(commits, last);
    if picked.is_empty() {
        return Ok(vec![]);
    }
    let mut args = vec!["log", "-z", "--no-walk=unsorted", LOG_FORMAT];
    args.extend(picked.iter().map(String::as_str));
    Ok(parse_log(runner, root, &runner.git_text(root, &args)?))
}

/// How many changes a `--since` window holds, for the note that says how sparsely it was swept.
pub fn window_note(runner: &Runner, root: &Path, since: &str, swept: usize) -> Option<String> {
    let total = window(runner, root, since).ok()?.len();
    (total > swept).then(|| {
        format!(
            "Swept {swept} {} spread across the {total} since {}",
            if swept == 1 { "change" } else { "changes" },
            since
                .strip_suffix(".ago")
                .map_or_else(|| since.to_owned(), |ago| format!("{} ago", ago.replace('.', " ")))
        )
    })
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
