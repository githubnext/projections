//! Candidates that can't run here, as the sweep's own extractions show: one whose every extraction failed is `blocked`,
//! with its first error, rather than `ready` with a signal. Explore can't predict every setup a candidate needs (a
//! repository's own code generation, a package it never installed), and a candidate no change touched is tried only on
//! changes outside its relevance hints, so without this one whose only extraction failed read as `ready` and `quiet`.
//! It costs no extraction and holds for every ecosystem. `-p <id>` still sweeps one.

use super::signal::{Signal, Tally};
use super::{context, failure_reason};
use serde_json::{Value, json};

/// The status of a candidate whose every extraction failed ([`Signal::Blocked`]).
pub const STATUS: &str = "blocked";

/// The first error of `projection`'s extractions, worded as [`failure_reason`] words a cell's: of a change it sampled by
/// its relevance hints when one failed, else of one outside them.
pub fn first_error<'a>(projection: &str, cells: impl IntoIterator<Item = &'a Value>) -> Option<String> {
    let failed: Vec<&Value> = cells
        .into_iter()
        .filter(|cell| cell["projection"] == projection && cell["status"] == "failed")
        .collect();
    failed
        .iter()
        .find(|cell| cell["outsideHints"] != true)
        .or(failed.first())
        .map(|cell| failure_reason(cell))
}

/// `row`, a ready candidate's, as a blocked one when its `tally` says every extraction failed: its status `blocked`
/// and its `error` the first of them, with no signal. Its counts stay.
pub fn mark<'a>(row: &mut Value, tally: &Tally, cells: impl IntoIterator<Item = &'a Value>) {
    if tally.signal != Signal::Blocked {
        return;
    }
    let id = row["projection"].as_str().unwrap_or_default().to_owned();
    row["status"] = json!(STATUS);
    let error = first_error(&id, cells).unwrap_or_else(|| "every extraction failed".to_owned());
    // The needs explore reported for it, which may be why ([`super::needs::failed_text`]).
    row["error"] = json!(match super::needs::failed_text(row) {
        Some(needs) => format!("{error}. And {needs}"),
        None => error,
    });
    if let Some(object) = row.as_object_mut() {
        object.remove("signal");
    }
}

/// Of `rows`, the ready candidates whose every extraction (of `cells`) failed, with their first errors. How often changes
/// touch them doesn't matter to that.
pub fn among(rows: &[Value], cells: &[Value]) -> Vec<(String, String)> {
    let ready: Vec<String> = rows
        .iter()
        .filter(|row| row["status"] == "ready")
        .filter_map(|row| row["projection"].as_str().map(str::to_owned))
        .collect();
    of(&ready, cells)
}

/// Of `ids`, those whose every extraction (of `cells`) failed, with their first errors: none for one `cells` doesn't
/// hold.
pub fn of(ids: &[String], cells: &[Value]) -> Vec<(String, String)> {
    ids.iter()
        .filter(|id| super::signal::tally(id, cells, None).signal == Signal::Blocked)
        .map(|id| (id.clone(), first_error(id, cells).unwrap_or_default()))
        .collect()
}

/// What adopting says of a blocked candidate it skips.
pub fn not_adopted(id: &str, error: &str) -> String {
    format!(
        "{id} isn't adopted: every extraction of it the latest sweep made failed, so it can't run here as proposed. The first error: {error}. Once that's fixed, sweep it again with `projections explore --sweep -p {id}`"
    )
}

/// A blocked candidate's lines in a sweep's text: its first error, what that means, and what it said around it.
pub fn text(id: &str, tally: &Tally, cells: &[Value]) -> String {
    let mut text = format!("  {id}: {STATUS}: {}\n", first_error(id, cells).unwrap_or_default());
    if let Some(note) = super::signal::note(tally) {
        text.push_str(&format!("    {note}\n"));
    }
    if let Some(cell) = cells.iter().find(|cell| cell["projection"] == id && cell["status"] == "failed") {
        for line in context(cell, &failure_reason(cell)) {
            text.push_str(&format!("      {line}\n"));
        }
    }
    text
}
