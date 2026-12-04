//! A sweep's `--since` window: what it means, which of its changes are swept, and how many it held.

use super::{Change, MAX_LAST};
use crate::runtime::Runner;
use anyhow::{Context, Result};
use std::path::Path;

/// Changes a `--since` window lists at most, before it picks the ones to sweep.
pub(super) const MAX_WINDOW: usize = 50_000;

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
pub fn spread(changes: Vec<Change>, last: usize) -> Vec<Change> {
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

/// How many changes a `--since` window holds, for the note that says how sparsely it was swept.
pub fn window_note(runner: &Runner, root: &Path, since: &str, swept: usize) -> Option<String> {
    let after = format!("--since={since}");
    let counted = |merges: bool| -> Option<usize> {
        let mut args = vec!["rev-list", "--count", "--first-parent", after.as_str()];
        if merges {
            args.push("--merges");
        }
        args.push("HEAD");
        runner.git_text(root, &args).ok()?.trim().parse().ok()
    };
    let (all, merges) = (counted(false)?, counted(true)?);
    let total = if merges > 0 && merges * 2 >= all { merges } else { all };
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
