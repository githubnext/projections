//! History sweeps: each projection across the repository's recent changes, so
//! people can see which projections show something on the changes this
//! repository actually makes before adopting any.
//!
//! The changes are the last merges into the current branch (each first-parent
//! merge compared with its first parent) when merges are how it takes changes,
//! or, in repositories that squash or rebase (even with a few old merges), the
//! last first-parent commits. Every
//! revision is extracted with the working tree's definition, so a sweep tests
//! the projection being tuned. Extractions are cached by the definition's
//! digest and the revision's Git tree, each revision is materialized once for
//! every projection, and at most [`DEFAULT_CONCURRENCY`] extractor processes
//! run at once.
//!
//! Bot changes ([`bots`]) and changes that only move versions are swept like
//! any other; they only count for less, or not at all, when projections are
//! ranked ([`signal`]). Neither changes an extraction, a comparison or a picture.

use crate::runtime::Runner;
use anyhow::{Context as _, Result};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex},
};

pub mod bots;
mod run;
pub mod signal;
mod titles;
mod window;

pub use titles::{history_note, merge_title};
use titles::{number, subject_of, title};

pub use run::run;
pub use window::{shallow_window_note, since, spread, window_note};

/// Changes swept by default.
pub const DEFAULT_LAST: usize = 20;
/// Changes swept at most.
pub const MAX_LAST: usize = 100;
/// Extractor processes running at once, by default.
pub const DEFAULT_CONCURRENCY: usize = 2;
/// Cached extractions kept at most; the oldest are dropped first.
const MAX_CACHED: usize = 2000;

/// One change to sweep: a revision compared with the one before it.
#[derive(Clone, Debug)]
pub struct Change {
    pub before: String,
    pub after: String,
    pub title: String,
    /// The pull request number its message names (`#123`), if any.
    pub number: Option<u64>,
    /// `merge` (a merge commit) or `commit`.
    pub kind: &'static str,
    pub date: String,
    /// Who made it: a commit's author, or the author of the pull request a merge merged.
    pub author: Option<String>,
    /// Whether a bot made it ([`bots`]), so it counts for less when projections are ranked.
    pub bot: bool,
}

impl Change {
    pub fn json(&self) -> Value {
        let mut value = json!({"before": self.before, "after": self.after, "title": self.title,
            "number": self.number, "kind": self.kind, "date": self.date, "bot": self.bot});
        if let Some(author) = &self.author {
            value["author"] = json!(author);
        }
        value
    }

    /// How a change reads: `#123`, else the short commit.
    pub fn label(&self) -> String {
        self.number
            .map_or_else(|| self.after[..self.after.len().min(8)].to_owned(), |number| format!("#{number}"))
    }
}

/// Changes from `git log -z --format=LOG_FORMAT`: each commit compared with its first parent. A merge's title comes
/// from its message, else from its merged branch's subject.
pub(super) const LOG_FORMAT: &str = "--format=%H%x09%P%x09%cI%x09%an%x09%ae%x09%cn%x09%ce%x09%s%x09%b";

pub(super) fn parse_log(runner: &Runner, root: &Path, text: &str) -> Vec<Change> {
    let records: Vec<Vec<&str>> = text
        .split('\0')
        .map(|record| record.trim_start_matches('\n').splitn(9, '\t').collect())
        .filter(|parts: &Vec<&str>| parts.len() >= 8)
        .collect();
    // A merge's pull request author is its merged branch's head author: every merge's, in one call.
    let merged: Vec<&str> = records.iter().filter_map(|parts| parts[1].split(' ').nth(1)).collect();
    let authors = authors(runner, root, &merged);
    records
        .into_iter()
        .filter_map(|parts| {
            let (commit, parents, date, subject) = (parts[0], parts[1], parts[2], parts[7]);
            let body = parts.get(8).copied().unwrap_or_default();
            let mut parents = parents.split(' ').filter(|parent| !parent.is_empty());
            let parent = parents.next()?;
            let second = parents.next();
            let merge = second.is_some();
            let (author, bot) = match second.and_then(|second| authors.get(second)) {
                Some((name, email)) => (name.clone(), bots::is_bot(name, email)),
                None => (
                    parts[3].to_owned(),
                    bots::is_bot(parts[3], parts[4]) || (!merge && bots::is_bot(parts[5], parts[6])),
                ),
            };
            Some(Change {
                before: parent.to_owned(),
                after: commit.to_owned(),
                title: title(subject, body, merge, || second.and_then(|second| subject_of(runner, root, second))),
                number: number(subject, merge),
                kind: if merge { "merge" } else { "commit" },
                date: date.to_owned(),
                author: Some(author),
                bot,
            })
        })
        .collect()
}

/// Each commit's author name and email; none when Git can't say.
fn authors(runner: &Runner, root: &Path, commits: &[&str]) -> HashMap<String, (String, String)> {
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

/// The last `last` changes into `HEAD`. They are the first-parent merges when
/// merges are how this branch takes changes: at least half of its last `last`
/// first-parent commits. Otherwise (a repository that squashes or rebases,
/// perhaps with a few old merges) they are the last first-parent commits
/// themselves, merges included. With `since` (a Git date, see [`since`]), they
/// are `last` changes spaced evenly across every change since then, so a busy
/// repository's sweep covers weeks rather than its last few hours.
pub fn changes(runner: &Runner, root: &Path, last: usize, since: Option<&str>) -> Result<Vec<Change>> {
    let last = last.clamp(1, MAX_LAST);
    if let Some(since) = since {
        return window::changes(runner, root, last, since);
    }
    let count = last.to_string();
    let log = |merges: bool| -> Result<Vec<Change>> {
        let mut args = vec!["log", "-z", "--first-parent", "--max-count", &count, LOG_FORMAT];
        if merges {
            args.push("--merges");
        }
        args.push("HEAD");
        Ok(parse_log(runner, root, &runner.git_text(root, &args)?))
    };
    let recent = log(false)?;
    if merges_dominate(&recent) {
        return log(true);
    }
    Ok(recent)
}

/// Whether merges are at least half of a branch's recent first-parent commits.
fn merges_dominate(recent: &[Change]) -> bool {
    let merges = recent.iter().filter(|change| change.kind == "merge").count();
    merges > 0 && merges * 2 >= recent.len()
}

/// Why fewer than `last` changes were found, when it is because the clone is
/// shallow: its history stops before them.
pub fn shallow_note(runner: &Runner, root: &Path, found: usize, last: usize) -> Option<String> {
    let last = last.clamp(1, MAX_LAST);
    if found >= last {
        return None;
    }
    let shallow = runner.git_text(root, &["rev-parse", "--is-shallow-repository"]).ok()?;
    (shallow == "true").then(|| {
        if found == 0 {
            "This is a shallow clone (--depth), so it has no history to sweep. \
             Fetch the history with `git fetch --unshallow`, then sweep again"
                .to_owned()
        } else {
            format!(
                "This is a shallow clone (--depth), so only {found} of the last {last} changes could be swept. \
                 Fetch the full history with `git fetch --unshallow` to sweep them all"
            )
        }
    })
}

/// Where the latest sweep's range is kept for this repository: the per-user cache, by Git common directory.
fn recorded_path(runner: &Runner) -> Option<std::path::PathBuf> {
    let name = crate::extraction_cache::repository_name(&runner.common_directory().ok()?);
    Some(crate::cache::base().ok()?.join("sweeps").join(format!("{name}.json")))
}

/// Remembers how many changes this repository's latest sweep covered, so
/// `adopt` looks for bookmarks across the same range (and `--since` window). A
/// sweep goes on without it, but should say why: `adopt` would otherwise use an
/// older range.
pub fn record(runner: &Runner, last: usize, since: Option<&str>) -> anyhow::Result<()> {
    recorded_path(runner).map_or(Ok(()), |path| record_at(&path, last, since))
}

/// Writes the record at `path`, creating its directories, the cache base among them, private whatever the umask.
fn record_at(path: &std::path::Path, last: usize, since: Option<&str>) -> anyhow::Result<()> {
    (|| {
        crate::cache::private_directory(path.parent().unwrap_or(path))?;
        std::fs::write(path, json!({"last": last, "since": since}).to_string())?;
        anyhow::Ok(())
    })()
    .context("Cannot record this sweep's range for `adopt`, which will look for bookmarks across an older one")
}

/// How many changes this repository's latest sweep covered, and the `--since` window it spread them across (as given),
/// if one was recorded.
pub fn recorded(runner: &Runner) -> Option<(usize, Option<String>)> {
    let text = std::fs::read_to_string(recorded_path(runner)?).ok()?;
    let value = serde_json::from_str::<Value>(&text).ok()?;
    let last = usize::try_from(value["last"].as_u64()?)
        .ok()
        .filter(|last| (1..=MAX_LAST).contains(last))?;
    Some((last, value["since"].as_str().map(str::to_owned)))
}

/// The projections a sweep tries by default: in a repository that defines its
/// own, those plus the candidates; otherwise just the candidates.
pub fn projections(runner: &Runner, candidates: &[Value]) -> Result<Vec<String>> {
    let root = runner.repository_root()?;
    let authored = crate::workspace::authored(&root);
    Ok(runner
        .discover("working-tree")?
        .into_iter()
        .filter(|definition| authored || candidates.iter().any(|candidate| candidate["id"] == definition["id"]))
        .filter_map(|definition| definition["id"].as_str().map(str::to_owned))
        .collect())
}

/// Extractions by definition digest and Git tree, shared by sweeps.
#[derive(Default)]
pub struct Cache {
    entries: Mutex<Entries>,
}

#[derive(Default)]
struct Entries {
    values: HashMap<String, Arc<Value>>,
    /// Keys, oldest first.
    order: std::collections::VecDeque<String>,
}

impl Cache {
    fn get(&self, key: &str) -> Option<Arc<Value>> {
        self.entries
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .values
            .get(key)
            .cloned()
    }

    fn insert(&self, key: String, value: Arc<Value>) {
        self.insert_bounded(key, value, MAX_CACHED);
    }

    fn insert_bounded(&self, key: String, value: Arc<Value>, limit: usize) {
        let mut entries = self.entries.lock().unwrap_or_else(|error| error.into_inner());
        if entries.values.insert(key.clone(), value).is_none() {
            entries.order.push_back(key);
        }
        while entries.order.len() > limit {
            if let Some(oldest) = entries.order.pop_front() {
                entries.values.remove(&oldest);
            }
        }
    }
}

/// A sweep's request.
pub struct Request<'a> {
    /// Projections the working tree defines (trials included).
    pub projections: Vec<String>,
    pub changes: Vec<Change>,
    pub cache: &'a Cache,
    pub concurrency: usize,
}

/// A finished cell: one projection on one change.
pub struct Cell {
    pub value: Value,
    /// The comparison, when the projection changed.
    pub comparison: Option<Arc<Value>>,
}

/// A sweep's results as text: per projection, best signal first, the changes
/// it showed something on and what its signal means; then which are worth a
/// look, which are likely noise and which never changed.
pub fn text(changes: &[Change], rows: &[Value], cells: &[Value]) -> String {
    let mut text = format!(
        "Swept {} recent change{}:\n",
        changes.len(),
        if changes.len() == 1 { "" } else { "s" }
    );
    if let Some(note) = bot_note(changes.iter().filter(|change| change.bot).count(), changes.len()) {
        text.push_str(&format!("  {note}\n"));
    }
    let ranked = signal::ranked(rows, &cells.iter().collect::<Vec<_>>());
    for (row, tally) in &ranked {
        let id = row["projection"].as_str().unwrap_or_default();
        let Some(tally) = tally else {
            text.push_str(&format!("  {id}: skipped. {}\n", row["error"].as_str().unwrap_or_default()));
            continue;
        };
        row_text(&mut text, id, tally, changes, cells);
    }
    let advice = signal::advice(&ranked);
    if !advice.is_empty() {
        text.push('\n');
        text.push_str(&advice);
    }
    if let Some(summary) = failures(cells) {
        text.push('\n');
        text.push_str(&summary);
        text.push('\n');
    }
    text
}

/// How many of a sweep's changes bots made, when any did: `7 of 20 changes were bot updates`, and what that means
/// for the ranking.
pub fn bot_note(bots: usize, changes: usize) -> Option<String> {
    (bots > 0).then(|| {
        format!(
            "{bots} of {changes} change{} {} bot update{} (Renovate, Dependabot, release bots), which count a quarter as much as other changes when ranking",
            if changes == 1 { "" } else { "s" },
            if bots == 1 { "was a" } else { "were" },
            if bots == 1 { "" } else { "s" },
        )
    })
}

/// How many of a sweep's cells failed, and the first reason, when any did.
pub fn failures(cells: &[Value]) -> Option<String> {
    let failed: Vec<&Value> = cells.iter().filter(|cell| cell["status"] == "failed").collect();
    let first = failed.first()?;
    let reason = failure_reason(first);
    let projection = first["projection"].as_str().unwrap_or_default();
    Some(if every_cell_failed(cells) {
        format!(
            "Every extraction failed ({} of {}), so this sweep shows nothing. The first, {projection}: {reason}",
            failed.len(),
            cells.len()
        )
    } else {
        format!(
            "{} of {} extractions failed. The first, {projection}: {reason}",
            failed.len(),
            cells.len()
        )
    })
}

/// Whether a sweep ran cells and every one failed.
pub fn every_cell_failed(cells: &[Value]) -> bool {
    !cells.is_empty() && cells.iter().all(|cell| cell["status"] == "failed")
}

/// A ready projection's lines: the changes it changed on, its signal and why it first failed.
fn row_text(text: &mut String, id: &str, tally: &signal::Tally, changes: &[Change], cells: &[Value]) {
    let mine: Vec<&Value> = cells.iter().filter(|cell| cell["projection"] == id).collect();
    let changed: Vec<String> = changes
        .iter()
        .filter_map(|change| {
            let cell = mine.iter().find(|cell| cell["after"] == change.after.as_str())?;
            (cell["status"] == "changed" && cell["versionOnly"] != true).then(|| {
                format!(
                    "{} ({} change{}, {} step{}{})",
                    change.label(),
                    cell["changes"],
                    if cell["changes"] == 1 { "" } else { "s" },
                    cell["steps"],
                    if cell["steps"] == 1 { "" } else { "s" },
                    if change.bot { ", bot update" } else { "" }
                )
            })
        })
        .collect();
    let bumped: Vec<String> = changes
        .iter()
        .filter(|change| {
            mine.iter()
                .any(|cell| cell["after"] == change.after.as_str() && cell["versionOnly"] == true)
        })
        .map(Change::label)
        .collect();
    text.push_str(&format!(
        "  {id}: changed in {} of {}{}{}{}\n",
        changed.len(),
        changes.len(),
        if changed.is_empty() {
            String::new()
        } else {
            format!(": {}", changed.join(", "))
        },
        if bumped.is_empty() {
            String::new()
        } else {
            format!("; only versions on {}", bumped.join(", "))
        },
        match mine.iter().find(|cell| cell["status"] == "failed") {
            Some(cell) if tally.failed > 0 => format!("; failed on {}: {}", tally.failed, failure_reason(cell)),
            _ => String::new(),
        },
    ));
    if let Some(note) = signal::note(tally) {
        text.push_str(&format!("    {note}\n"));
    }
    // What the extractor said before the reason the summary line gives.
    if let Some(stderr) = mine
        .iter()
        .find(|cell| cell["status"] == "failed")
        .and_then(|cell| cell["stderr"].as_str())
    {
        let said: Vec<&str> = last_lines(stderr.trim_end(), 5).collect();
        for line in &said[..said.len().saturating_sub(1)] {
            text.push_str(&format!("      {line}\n"));
        }
    }
}

/// Why a swept cell failed, in the extractor's own words when it said any (its last line of standard error that isn't
/// part of a stack trace), else the runner's.
pub fn failure_reason(cell: &Value) -> String {
    let said = cell["stderr"].as_str().and_then(|stderr| {
        // A kept tail (`…` and the end of stderr) starts partway through a line, which says nothing whole.
        let whole = match stderr.strip_prefix('…') {
            Some(tail) => tail.split_once('\n').map_or("", |(_, rest)| rest),
            None => stderr,
        };
        whole
            .lines()
            .rev()
            .filter(|line| !stack_frame(line))
            .map(str::trim)
            .find(|line| !line.is_empty())
    });
    said.or(cell["error"].as_str()).unwrap_or("it failed").to_owned()
}

/// Whether a line is part of a .NET, Java or JavaScript stack trace (`   at Program.Main()`,
/// `   ... N more`, or `--- End of ...`) rather than an error message.
fn stack_frame(line: &str) -> bool {
    let trimmed = line.trim_start();
    (trimmed.len() < line.len() && (trimmed.starts_with("at ") || trimmed.starts_with("... "))) || trimmed.starts_with("--- End of ")
}

/// The last `count` lines of `text`.
fn last_lines(text: &str, count: usize) -> impl Iterator<Item = &str> {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(count);
    lines.into_iter().skip(start)
}

#[cfg(test)]
mod tests;
