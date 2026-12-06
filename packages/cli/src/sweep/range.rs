//! The range a sweep covered, remembered for `adopt`: how many changes, the `--since` window as the sweep resolved it,
//! and the very changes it swept back from its `HEAD`.

use super::{Change, MAX_LAST, Window, window};
use crate::runtime::Runner;
use anyhow::{Context as _, Result};
use serde_json::{Value, json};
use std::path::Path;

/// Where the latest sweep's range is kept for this repository: the per-user cache, by Git common directory.
pub(super) fn recorded_path(runner: &Runner) -> Option<std::path::PathBuf> {
    let name = crate::extraction_cache::repository_name(&runner.common_directory().ok()?);
    Some(crate::cache::base().ok()?.join("sweeps").join(format!("{name}.json")))
}

/// The range a sweep covered, remembered so `adopt` looks for bookmarks across the same changes: how many, the
/// `--since` window as it was resolved when the sweep ran, the `HEAD` it swept back from, and the changes themselves.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Range {
    pub last: usize,
    pub since: Option<Window>,
    pub head: Option<String>,
    /// Each change's commit, in order.
    pub commits: Vec<String>,
}

impl Range {
    /// The range a sweep of `changes` into `head` covered.
    pub fn new(last: usize, since: Option<Window>, head: Option<String>, changes: &[Change]) -> Self {
        Self {
            last,
            since,
            head,
            commits: changes.iter().map(|change| change.after.clone()).collect(),
        }
    }

    fn json(&self) -> Value {
        json!({"last": self.last, "since": self.since.as_ref().map(|window| &window.given),
            "start": self.since.as_ref().map(|window| window.start), "head": self.head, "commits": self.commits})
    }

    pub(super) fn from_json(value: &Value) -> Option<Self> {
        let last = usize::try_from(value["last"].as_u64()?)
            .ok()
            .filter(|last| (1..=MAX_LAST).contains(last))?;
        let since = match (value["since"].as_str(), value["start"].as_i64()) {
            (Some(given), Some(start)) => Some(Window {
                given: given.to_owned(),
                start,
            }),
            // An older record kept the window only as given; it is resolved again.
            (Some(given), None) => Some(Window {
                given: given.to_owned(),
                start: i64::MIN,
            }),
            _ => None,
        };
        let commits: Vec<String> = value["commits"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|commit| commit.len() >= 40 && commit.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .map(str::to_owned)
            .take(MAX_LAST)
            .collect();
        Some(Self {
            last,
            since,
            head: value["head"].as_str().map(str::to_owned),
            commits,
        })
    }

    /// The changes `adopt` looks for bookmarks in: the very changes the sweep swept while `HEAD` is the one it swept
    /// back from; after `HEAD` moved, the latest of the same range, from the window as the sweep resolved it. And
    /// which of the two it is, in words, and whether they are the very changes swept.
    pub fn changes(&self, runner: &Runner, root: &Path) -> Result<(Vec<Change>, String, bool)> {
        let window = match &self.since {
            Some(window) if window.start == i64::MIN => Some(Window::resolve(runner, root, &window.given)?),
            other => other.clone(),
        };
        let head = runner.resolve(root, "HEAD").ok();
        let plural = |count: usize| if count == 1 { "change" } else { "changes" };
        if !self.commits.is_empty() && head.is_some() && head == self.head {
            let changes = window::read(runner, root, &self.commits)?;
            if changes.len() == self.commits.len() {
                let range = match &window {
                    Some(window) => format!(
                        ", since {} (--since {}, resolved when it swept)",
                        crate::runtime::utc(window.start),
                        window.given
                    ),
                    None => format!(" (--last {})", self.last),
                };
                let which = format!("the {} {} the latest sweep swept{range}", changes.len(), plural(changes.len()));
                return Ok((changes, which, true));
            }
        }
        let range = match &window {
            Some(window) => format!(
                "{} {} since {} (--since {}, as the latest sweep resolved it)",
                self.last,
                plural(self.last),
                crate::runtime::utc(window.start),
                window.given
            ),
            None => format!("the last {} {}, as the latest sweep swept", self.last, plural(self.last)),
        };
        let changes = super::changes(runner, root, self.last, window.as_ref())?;
        let moved = if self.head.is_some() && head != self.head {
            " (HEAD moved since that sweep, so these are its latest changes now)"
        } else {
            ""
        };
        Ok((changes, format!("{range}{moved}"), false))
    }
}

/// Remembers the range this repository's latest sweep covered, so `adopt` looks for bookmarks across the same changes.
/// A sweep goes on without it, but should say why: `adopt` would otherwise use an older range.
pub fn record(runner: &Runner, range: &Range) -> anyhow::Result<()> {
    recorded_path(runner).map_or(Ok(()), |path| record_at(&path, range))
}

/// Writes the record at `path`, creating its directories, the cache base among them, private whatever the umask.
pub(super) fn record_at(path: &std::path::Path, range: &Range) -> anyhow::Result<()> {
    (|| {
        crate::cache::private_directory(path.parent().unwrap_or(path))?;
        std::fs::write(path, range.json().to_string())?;
        anyhow::Ok(())
    })()
    .context("Cannot record this sweep's range for `adopt`, which will look for bookmarks across an older one")
}

/// The range this repository's latest sweep covered, if one was recorded.
pub fn recorded(runner: &Runner) -> Option<Range> {
    let text = std::fs::read_to_string(recorded_path(runner)?).ok()?;
    Range::from_json(&serde_json::from_str::<Value>(&text).ok()?)
}

/// The changes `adopt` looks for bookmarks in, given its `--last` and `--since`, and the notes that say which: unset,
/// the latest sweep's range ([`Range::changes`]); else the last `last` (20 by default), spread across `since`
/// resolved now. The notes also say when a shallow clone's history stops short.
pub fn adopt_changes(runner: &Runner, root: &Path, last: Option<u16>, since: Option<&str>) -> Result<(Vec<Change>, Vec<String>)> {
    let mut notes = Vec::new();
    let recorded = recorded(runner).filter(|_| last.is_none() && since.is_none());
    let (last, windowed, changes) = match &recorded {
        Some(range) => {
            let (changes, which, exact) = range.changes(runner, root)?;
            if range.last != super::DEFAULT_LAST || range.since.is_some() || !exact {
                notes.push(format!("Bookmarks are from {which}; use --last or --since to choose others"));
            }
            (range.last, range.since.is_some(), changes)
        }
        None => {
            let last = last.map_or(super::DEFAULT_LAST, usize::from);
            let window = since.map(|since| Window::resolve(runner, root, since)).transpose()?;
            let changes = super::changes(runner, root, last, window.as_ref())?;
            if let Some(window) = &window {
                notes.push(format!("Bookmarks are from {} changes since {}", changes.len(), window.describe()));
            }
            (last, window.is_some(), changes)
        }
    };
    notes.extend(match windowed {
        false => super::shallow_note(runner, root, changes.len(), last),
        true => super::shallow_window_note(runner, root),
    });
    Ok((changes, notes))
}
