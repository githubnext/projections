//! The bookmarks adopting adds: the changes a sweep showed a projection's
//! most-changed cells on, merged into the repository's bookmarks file.

use super::{Change, current};
use crate::{artifact, json_text, sweep};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::path::Path;

pub(super) use crate::project::BOOKMARKS;
/// Bookmarks a file holds at most.
const MAX_BOOKMARKS: usize = 100;

/// A change worth bookmarking for a projection.
#[derive(Clone, Debug)]
pub struct Highlight {
    pub projection: String,
    pub change: sweep::Change,
    pub changes: u64,
}

/// Most items one change may change and still be bookmarked. A bookmark is a
/// picture someone reads change by change; past a couple of hundred changed
/// items (a regenerated lockfile, a deleted directory, a moved package) it is a
/// wall of colour, and the renderers' own limits are far higher.
pub const MAX_CHANGED_ITEMS: u64 = 200;
/// Most step boundaries a renderer may declare: the renderer SDK's `rendererLimits.steps`.
pub const RENDERER_STEPS: u64 = 1000;
/// Most item IDs a host filters a picture to: the renderer SDK's `rendererLimits.filterIds`.
pub const RENDERER_FILTER_IDS: u64 = 20_000;

/// A change adopting passed over for a bookmark, and why.
#[derive(Clone, Debug)]
pub struct Skipped {
    pub projection: String,
    pub change: sweep::Change,
    pub changes: u64,
    /// `changes`, `steps` or `items`: which bound its picture exceeds.
    pub reason: &'static str,
    pub message: String,
}

impl Skipped {
    pub fn json(&self) -> Value {
        json!({"projection": self.projection, "change": self.change.json(), "changes": self.changes,
            "reason": self.reason, "message": self.message})
    }

    /// One line for standard error.
    pub fn line(&self) -> String {
        format!("skipped {} for {}: {}", self.change.label(), self.projection, self.message)
    }
}

/// The changes a projection's bookmarks are on, and the ones passed over for them.
#[derive(Clone, Debug, Default)]
pub struct Highlights {
    pub found: Vec<Highlight>,
    pub skipped: Vec<Skipped>,
}

/// Which bound a picture exceeds (`changes`, `steps` or `items`), and the message saying so.
type Oversized = (&'static str, String);

/// Why a swept cell's picture is too large to bookmark, if it is: its changed
/// items, steps (each a renderer declares) and drawn items (each a host may
/// filter to), from the sweep's comparison.
fn oversized(cell: &Value) -> Option<Oversized> {
    let count = |key: &str| cell[key].as_u64().unwrap_or(0);
    let (changes, steps, items) = (count("changes"), count("steps"), count("items"));
    if steps > RENDERER_STEPS {
        Some((
            "steps",
            format!("its picture has {steps} steps, more than the {RENDERER_STEPS} a renderer can declare"),
        ))
    } else if items > RENDERER_FILTER_IDS {
        Some((
            "items",
            format!("its picture draws {items} items, more than the {RENDERER_FILTER_IDS} a host can filter"),
        ))
    } else if changes > MAX_CHANGED_ITEMS {
        Some((
            "changes",
            format!("it changed {changes} items, more than the {MAX_CHANGED_ITEMS} a readable picture shows"),
        ))
    } else {
        None
    }
}

/// A projection's most-changed swept changes, most first, at most `count`,
/// passing over (and reporting) any whose picture would be too large to read
/// (see `oversized`) for the next most-changed. A change that only moved
/// versions (`versionOnly`) changed nothing it shows, so it is never one.
pub fn highlights(projection: &str, changes: &[sweep::Change], cells: &[Value], count: usize) -> Highlights {
    let mut ranked: Vec<(usize, bool, Highlight, Option<Oversized>)> = cells
        .iter()
        .filter(|cell| cell["projection"] == projection && cell["status"] == "changed" && cell["versionOnly"] != true)
        .filter_map(|cell| {
            let (index, change) = changes
                .iter()
                .enumerate()
                .find(|(_, change)| cell["after"] == change.after.as_str() && cell["before"] == change.before.as_str())?;
            let highlight = Highlight {
                projection: projection.to_owned(),
                change: change.clone(),
                changes: cell["changes"].as_u64().unwrap_or(0),
            };
            Some((index, sweep::presence::outside(cell), highlight, oversized(cell)))
        })
        .collect();
    // A change that added or removed what it describes counts every item as changed, which says nothing about its
    // size: it comes after every other change, whatever its count. Equal counts keep the newest first, the order of
    // `changes`, whatever order the cells came in: a sweep reports the cells it reused before the ones it extracted.
    ranked.sort_by_key(|(index, outside, highlight, _)| (*outside, std::cmp::Reverse(highlight.changes), *index));
    let mut result = Highlights::default();
    for (_, _, highlight, oversized) in ranked {
        if result.found.len() >= count {
            break;
        }
        match oversized {
            None => result.found.push(highlight),
            Some((reason, message)) => result.skipped.push(Skipped {
                projection: highlight.projection,
                change: highlight.change,
                changes: highlight.changes,
                reason,
                message,
            }),
        }
    }
    result
}

pub(super) fn bookmark_id(highlight: &Highlight) -> String {
    let label = highlight
        .change
        .number
        .map_or_else(|| highlight.change.after.chars().take(8).collect(), |number| format!("pr-{number}"));
    let mut id = format!("{}-{label}", highlight.projection);
    id.truncate(100);
    id
}

/// The bookmarks file's text, laid out like its current text when there is one.
fn bookmarks_text(file: &Value, before: Option<&str>) -> Result<String> {
    json_text::render(
        file,
        before,
        &["format", "version", "bookmarks", "id", "title", "projectionId", "before", "after"],
    )
}

/// The bookmarks file with `highlights` merged in (none that duplicate a
/// bookmark, and at most the file's limit), and the bookmarks added.
pub(super) fn bookmark_change(root: &Path, highlights: &[Highlight]) -> Result<(Option<Change>, Vec<Value>)> {
    let mut bookmarked = Vec::new();
    let bookmarks = crate::project::path(BOOKMARKS);
    let before = current(root, &bookmarks)?;
    let mut file = match &before {
        Some(text) => artifact::parse(text).with_context(|| format!("{BOOKMARKS} is not valid JSON"))?,
        None => json!({"format": "projections.bookmarks", "version": 0, "bookmarks": []}),
    };
    ensure!(
        file["format"] == "projections.bookmarks" && file["version"] == 0,
        "{BOOKMARKS} is not a version 0 bookmarks file"
    );
    let list = file["bookmarks"]
        .as_array_mut()
        .with_context(|| format!("{BOOKMARKS} has no bookmarks array"))?;
    for highlight in highlights {
        let id = bookmark_id(highlight);
        let duplicate = list.iter().any(|bookmark| {
            bookmark["id"] == id.as_str()
                || (bookmark["projectionId"] == highlight.projection.as_str()
                    && bookmark["before"] == highlight.change.before.as_str()
                    && bookmark["after"] == highlight.change.after.as_str())
        });
        if duplicate || list.len() >= MAX_BOOKMARKS {
            continue;
        }
        let title = match highlight.change.number {
            Some(number) => format!("#{number} {}", highlight.change.title),
            None => highlight.change.title.clone(),
        };
        list.push(
            json!({"id": id, "title": title.chars().take(200).collect::<String>(), "projectionId": highlight.projection,
            "before": highlight.change.before, "after": highlight.change.after}),
        );
        bookmarked.push(json!({"id": id, "projection": highlight.projection, "change": highlight.change.json()}));
    }
    let change = if bookmarked.is_empty() {
        None
    } else {
        let after = bookmarks_text(&file, before.as_deref())?;
        Some(Change {
            path: bookmarks,
            before,
            after,
        })
    };
    Ok((change, bookmarked))
}

/// Why `id` got no bookmarks from `found`, its highlights from `cells` (its own cells, on `span`, the changes it was
/// swept on, in words), when it got none: the note adopt prints. A failed cell is never counted as no change: a sweep
/// whose cells all failed says so with the first failure's reason, one where some failed says how many and why, and only
/// one with none failed says it moved only versions or showed no change. It counts every cell, those outside the
/// projection's relevance hints too, so it names no signal, which leaves those out. `changes` is how many changes adopt
/// looked in.
pub fn unbookmarked(id: &str, span: &str, changes: usize, cells: &[&Value], found: &Highlights) -> Option<String> {
    if !found.found.is_empty() {
        return None;
    }
    if !found.skipped.is_empty() {
        return Some(format!("{id} has no bookmarks: every change it showed was too large to read"));
    }
    let failed: Vec<&&Value> = cells.iter().filter(|cell| cell["status"] == "failed").collect();
    if let Some(first) = failed.first() {
        let reason = sweep::failure_reason(first);
        if failed.len() == cells.len() {
            return Some(format!("{id} has no bookmarks: it failed on every one of {span}: {reason}"));
        }
        return Some(format!(
            "{id} has no bookmarks: it failed on {} of {span} ({reason}), and showed no change on the other {}",
            failed.len(),
            cells.len() - failed.len()
        ));
    }
    if cells.iter().any(|cell| cell["versionOnly"] == true) {
        return Some(format!(
            "{id} only moved versions in the last {changes} changes (a dependency or action bump), so nothing was bookmarked"
        ));
    }
    Some(format!("{id} showed no change in {span}, so nothing was bookmarked"))
}

/// Why Git ignores the bookmarks file, when it does (an untracked file a `.gitignore` rule matches, such as `.*`): the
/// rule, what that means and how to fix it. Then the file isn't committed, and `bookmark list`, `bookmark run` and
/// `view show`, which read the working tree through Git, don't find its bookmarks.
pub fn ignored(runner: &crate::runtime::Runner, root: &Path) -> Option<String> {
    let path = crate::project::path(BOOKMARKS);
    // `<source>:<line>:<pattern>\t<path>`; a tracked file isn't ignored, and a `!` pattern is the one that unignores it.
    let matched = runner.git_text(root, &["check-ignore", "-v", "--", &path]).ok()?;
    ignored_by(&matched, &path)
}

/// Warns once on stderr, whatever the output, when the bookmarks file adopt's `result` writes (or would) is ignored
/// ([`ignored`]); and, for `--json` (`json`), the warning for its notes too.
pub fn warn_if_ignored(runner: &crate::runtime::Runner, root: &Path, result: &Value, json: bool) -> Option<String> {
    let path = crate::project::path(BOOKMARKS);
    let writes = result["files"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|file| file["path"] == path.as_str());
    let ignored = writes.then(|| ignored(runner, root)).flatten()?;
    eprintln!("projections: warning: {ignored}");
    json.then_some(ignored)
}

/// What [`ignored`] says, given what `git check-ignore -v` said about the bookmarks file at `path`.
pub(super) fn ignored_by(matched: &str, path: &str) -> Option<String> {
    let (rule, _) = matched.split_once('\t')?;
    let mut parts = rule.splitn(3, ':');
    let (source, line, pattern) = (parts.next()?, parts.next()?, parts.next()?);
    // A `.gitignore`'s patterns are relative to its directory; other sources' to the repository's root.
    let directory = source
        .strip_suffix(".gitignore")
        .filter(|directory| directory.is_empty() || directory.ends_with('/'))
        .unwrap_or_default();
    let negated = path.strip_prefix(directory).unwrap_or(path);
    (!pattern.starts_with('!')).then(|| {
        format!(
            "{source}:{line} (`{pattern}`) ignores {path}, so Git won't commit it and `projections bookmark list`, `bookmark run` and `view show` won't find its bookmarks. \
             Add `!{negated}` to {source}, or commit it with `git add -f {path}`"
        )
    })
}
