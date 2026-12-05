//! History sweeps: each projection across the repository's recent changes, so
//! people can see which projections show something on the changes this
//! repository actually makes before adopting any.
//!
//! The changes are the current branch's first-parent history: each
//! first-parent commit, whether a merge or a squash, compared with its first
//! parent, so a repository that merges, squashes or mixes the two has every
//! change it took swept. Every
//! revision is extracted with the working tree's definition, so a sweep tests
//! the projection being tuned. Extractions are cached by the definition's
//! digest and the revision's Git tree, each revision is materialized once for
//! every projection, and at most [`DEFAULT_CONCURRENCY`] extractor processes
//! run at once.

use crate::runtime::Runner;
use anyhow::{Context as _, Result};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex},
};

mod reason;
pub mod results;
mod reuse;
mod run;
pub mod signal;
mod titles;
mod window;

pub use titles::{history_note, merge_title};
use titles::{number, subject_of, title};

use reason::context;
pub use reason::failure_reason;
pub use results::Results;
pub use reuse::Swept;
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
}

impl Change {
    pub fn json(&self) -> Value {
        json!({"before": self.before, "after": self.after, "title": self.title,
            "number": self.number, "kind": self.kind, "date": self.date})
    }

    /// How a change reads: `#123`, else the short commit.
    pub fn label(&self) -> String {
        self.number
            .map_or_else(|| self.after[..self.after.len().min(8)].to_owned(), |number| format!("#{number}"))
    }
}

/// Changes from `git log -z --format=LOG_FORMAT`: each commit compared with its first parent. A merge's title comes
/// from its message, else from its merged branch's subject.
pub(super) const LOG_FORMAT: &str = "--format=%H%x09%P%x09%cI%x09%s%x09%b";

pub(super) fn parse_log(runner: &Runner, root: &Path, text: &str) -> Vec<Change> {
    text.split('\0')
        .filter_map(|record| {
            let mut parts = record.trim_start_matches('\n').splitn(5, '\t');
            let (commit, parents, date, subject) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
            let body = parts.next().unwrap_or_default();
            let mut parents = parents.split(' ').filter(|parent| !parent.is_empty());
            let parent = parents.next()?;
            let second = parents.next();
            let merge = second.is_some();
            Some(Change {
                before: parent.to_owned(),
                after: commit.to_owned(),
                title: title(subject, body, merge, || second.and_then(|second| subject_of(runner, root, second))),
                number: number(subject, merge),
                kind: if merge { "merge" } else { "commit" },
                date: date.to_owned(),
            })
        })
        .collect()
}

/// The last `last` changes into `HEAD`: its last first-parent commits, each
/// one change whether it is a merge or a squash (or a rebased or pushed
/// commit), compared with its first parent. With `since` (a Git date, see
/// [`since`]), they are `last` changes spaced evenly across every first-parent
/// commit since then, so a busy repository's sweep covers weeks rather than its
/// last few hours.
pub fn changes(runner: &Runner, root: &Path, last: usize, since: Option<&str>) -> Result<Vec<Change>> {
    let last = last.clamp(1, MAX_LAST);
    if let Some(since) = since {
        return window::changes(runner, root, last, since);
    }
    let count = last.to_string();
    let args = ["log", "-z", "--first-parent", "--max-count", &count, LOG_FORMAT, "HEAD"];
    Ok(parse_log(runner, root, &runner.git_text(root, &args)?))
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
/// own, those plus the candidates; otherwise just the candidates. A definition
/// file that isn't valid is tried too, so its row fails with the validation
/// error, as it does when `-p` names it, rather than being left out.
pub fn projections(runner: &Runner, candidates: &[Value]) -> Result<Vec<String>> {
    let root = runner.repository_root()?;
    let authored = crate::workspace::authored(&root);
    let (definitions, invalid) = runner.discover_all("working-tree")?;
    let mut seen = std::collections::BTreeSet::new();
    Ok(definitions
        .iter()
        .filter(|definition| authored || candidates.iter().any(|candidate| candidate["id"] == definition["id"]))
        .chain(&invalid)
        .filter_map(|item| item["id"].as_str().map(str::to_owned))
        .filter(|id| seen.insert(id.clone()))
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
    /// The latest sweep's kept results, to reuse the cells that still match instead of extracting them again.
    pub reuse: Option<&'a Results>,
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
    let ranked = signal::ranked(rows, &cells.iter().collect::<Vec<_>>());
    for (row, tally) in &ranked {
        let id = row["projection"].as_str().unwrap_or_default();
        let Some(tally) = tally else {
            let outcome = if row["status"] == "failed" { "failed" } else { "skipped" };
            text.push_str(&format!("  {id}: {outcome}. {}\n", row["error"].as_str().unwrap_or_default()));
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

/// The changes that added or removed what a projection describes, or lacked it on both sides (`signal::outside`), in
/// words: `; added on #12; absent on 9`. Empty when every change had it on both sides.
fn presence_text(mine: &[&Value], changes: &[Change]) -> String {
    let on = |presence: &str| -> Vec<String> {
        changes
            .iter()
            .filter(|change| {
                mine.iter()
                    .any(|cell| cell["after"] == change.after.as_str() && cell["presence"] == presence)
            })
            .map(Change::label)
            .collect()
    };
    let mut text = String::new();
    for presence in ["added", "removed"] {
        let labels = on(presence);
        if !labels.is_empty() {
            text.push_str(&format!("; {presence} on {}", labels.join(", ")));
        }
    }
    let absent = on("absent").len();
    if absent > 0 {
        text.push_str(&format!(
            "; absent at both revisions of {absent} change{}",
            if absent == 1 { "" } else { "s" }
        ));
    }
    text
}

/// A ready projection's lines: the changes it changed on, its signal and why it first failed.
fn row_text(text: &mut String, id: &str, tally: &signal::Tally, changes: &[Change], cells: &[Value]) {
    let mine: Vec<&Value> = cells.iter().filter(|cell| cell["projection"] == id).collect();
    let changed: Vec<String> = changes
        .iter()
        .filter_map(|change| {
            let cell = mine.iter().find(|cell| cell["after"] == change.after.as_str())?;
            (cell["status"] == "changed" && cell["versionOnly"] != true && !signal::outside(cell)).then(|| {
                format!(
                    "{} ({} change{}, {} step{})",
                    change.label(),
                    cell["changes"],
                    if cell["changes"] == 1 { "" } else { "s" },
                    cell["steps"],
                    if cell["steps"] == 1 { "" } else { "s" }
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
    // Failures first, with their count, so a projection that failed is never read as one that showed nothing.
    let failed = match mine.iter().find(|cell| cell["status"] == "failed") {
        Some(cell) if tally.signal == signal::Signal::Failed => format!("{}: {}", tally.failed_text(), failure_reason(cell)),
        Some(cell) => format!("partial, {}: {}; ", tally.failed_text(), failure_reason(cell)),
        None => String::new(),
    };
    let ran = if tally.failed > 0 {
        format!("the {} it ran on", tally.judged)
    } else {
        changes.len().to_string()
    };
    text.push_str(&if tally.signal == signal::Signal::Failed {
        format!("  {id}: {failed}\n")
    } else {
        format!(
            "  {id}: {failed}changed in {} of {ran}{}{}{}\n",
            changed.len(),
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
            presence_text(&mine, changes),
        )
    });
    if let Some(note) = signal::note(tally) {
        text.push_str(&format!("    {note}\n"));
    }
    if let Some(cell) = mine.iter().find(|cell| cell["status"] == "failed") {
        for line in context(cell, &failure_reason(cell)) {
            text.push_str(&format!("      {line}\n"));
        }
    }
}

#[cfg(test)]
mod tests;
