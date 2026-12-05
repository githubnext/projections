//! Running a sweep: each projection's working-tree definition prepared once,
//! a bounded pool of workers extracting every revision the changes name into
//! the shared cache, and each change's cells reported as soon as both of its
//! revisions are done.

use super::{CONSECUTIVE_TIMEOUTS, Cache, Cell, Change, Request};
use crate::{
    artifact,
    runtime::{Prepared, Runner, TrustRequired},
};
use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::{
    collections::{BTreeSet, HashMap},
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};

/// Runs a sweep, reporting each projection row's failure and each cell as it
/// finishes. Rows: `{projection, status: "ready"|"trust"|"failed", error?}`;
/// cells: `{projection, before, after, status: "changed"|"unchanged"|"failed", changes, steps, counts, error?, reason?, stderr?, skipped?}`,
/// `stderr` being the end of a failed extractor's stderr and `reason` why it failed, chosen from all of it. With
/// `stop_on_timeouts`, a projection that timed out on [`CONSECUTIVE_TIMEOUTS`]
/// consecutive revisions has the rest skipped (their cells `failed` and
/// `skipped`) and its row reported again once the sweep ends:
/// `{projection, status: "timedOut", timeouts, skipped, error}`.
pub fn run(runner: &Runner, request: Request<'_>, on_row: &(dyn Fn(Value) + Sync), on_cell: &(dyn Fn(Cell) + Sync)) -> Result<()> {
    let root = runner.repository_root()?;
    let prepared = prepare(runner, &request.projections, on_row);
    if prepared.is_empty() {
        return Ok(());
    }
    let commits = revisions(&request.changes);
    let trees: HashMap<String, String> = commits
        .iter()
        .map(|commit| Ok((commit.clone(), runner.tree(&root, commit)?)))
        .collect::<Result<_>>()?;
    let sweep = Sweep {
        runner,
        project: crate::project::directory(&root),
        changes: &request.changes,
        cache: request.cache,
        prepared,
        commits,
        trees,
        failures: Mutex::new(HashMap::new()),
        stop_on_timeouts: request.stop_on_timeouts,
        timeouts: Mutex::new(HashMap::new()),
        done: Mutex::new(BTreeSet::new()),
        emitted: Mutex::new(BTreeSet::new()),
        next: AtomicUsize::new(0),
        on_cell,
    };
    std::thread::scope(|scope| -> Result<()> {
        let handles: Vec<_> = (0..request.concurrency.clamp(1, 8)).map(|_| scope.spawn(|| sweep.work())).collect();
        for handle in handles {
            handle.join().map_err(|_| anyhow::anyhow!("A sweep worker panicked"))??;
        }
        Ok(())
    })
    .context("The sweep failed")?;
    sweep.report_timeouts(on_row);
    Ok(())
}

/// Each projection's working-tree definition, prepared once, reporting each
/// projection's row.
fn prepare(runner: &Runner, projections: &[String], on_row: &(dyn Fn(Value) + Sync)) -> Vec<(String, Prepared)> {
    let mut prepared = Vec::new();
    for id in projections {
        match runner.prepare(id, "working-tree") {
            Ok(definition) => {
                on_row(
                    json!({"projection": id, "status": "ready", "requiresTrust": crate::extractors::requires_trust(&definition.definition)}),
                );
                prepared.push((id.clone(), definition));
            }
            Err(error) if error.chain().any(|cause| cause.is::<TrustRequired>()) => on_row(json!({
                "projection": id, "status": "trust",
                "error": "It runs repository code: start with --trust to sweep it",
            })),
            Err(error) => on_row(json!({"projection": id, "status": "failed", "error": format!("{error:#}")})),
        }
    }
    prepared
}

/// Revisions in the order their changes come, each once.
fn revisions(changes: &[Change]) -> Vec<String> {
    let mut commits: Vec<String> = Vec::new();
    for change in changes {
        for commit in [&change.after, &change.before] {
            if !commits.contains(commit) {
                commits.push(commit.clone());
            }
        }
    }
    commits
}

/// One running sweep's state, shared by its workers.
struct Sweep<'a> {
    runner: &'a Runner,
    /// The project's directory in the working tree, whose definitions the sweep tries.
    project: std::path::PathBuf,
    changes: &'a [Change],
    cache: &'a Cache,
    prepared: Vec<(String, Prepared)>,
    /// The revisions to extract, in order.
    commits: Vec<String>,
    /// Each revision's Git tree.
    trees: HashMap<String, String>,
    /// Failures by (projection, commit), for this sweep only: `{error, stderr?, skipped?}`.
    failures: Mutex<HashMap<(String, String), Value>>,
    /// Whether a projection that keeps timing out has its other revisions skipped.
    stop_on_timeouts: bool,
    /// Each projection's timeouts, by projection.
    timeouts: Mutex<HashMap<String, Timeouts>>,
    /// Revisions every projection has finished.
    done: Mutex<BTreeSet<String>>,
    /// Changes whose cells were reported, by index.
    emitted: Mutex<BTreeSet<usize>>,
    /// The next revision a worker takes.
    next: AtomicUsize,
    on_cell: &'a (dyn Fn(Cell) + Sync),
}

impl Sweep<'_> {
    fn key(&self, prepared: &Prepared, commit: &str) -> String {
        format!("{}|{}", prepared.digest, self.trees[commit])
    }

    fn cancelled(&self) -> bool {
        self.runner.cancel.load(Ordering::SeqCst)
    }

    /// Takes revisions until none are left (or the sweep is cancelled),
    /// extracting each and reporting the changes it completes.
    fn work(&self) -> Result<()> {
        loop {
            if self.cancelled() {
                return Ok(());
            }
            let index = self.next.fetch_add(1, Ordering::SeqCst);
            let Some(commit) = self.commits.get(index) else {
                return Ok(());
            };
            if !self.extract(index, commit) {
                return Ok(());
            }
            self.emit(commit);
        }
    }

    /// Extracts `commit`, the `index`th revision, for every projection the
    /// cache lacks it for, recording failures and skipping projections that
    /// stopped on timeouts. False when the sweep was cancelled meanwhile.
    fn extract(&self, index: usize, commit: &str) -> bool {
        let missing: Vec<&(String, Prepared)> = self
            .prepared
            .iter()
            .filter(|(_, definition)| self.cache.get(&self.key(definition, commit)).is_none())
            .filter(|(id, _)| !self.skipped(id, commit))
            .collect();
        if missing.is_empty() {
            return true;
        }
        // A fresh runner per revision: its own revision state, and its recorded output freed after.
        let local = self.runner.detached();
        let captured = match local.captured(commit) {
            Ok(captured) => captured,
            Err(error) => {
                for (id, _) in missing {
                    self.fail(id, commit, json!({"error": format!("{error:#}")}));
                }
                return true;
            }
        };
        for (id, definition) in missing {
            if self.cancelled() {
                return false;
            }
            if self.skipped(id, commit) {
                continue;
            }
            match local.detached().extract_captured(&captured, definition) {
                Ok(document) => self.cache.insert(self.key(definition, commit), Arc::new(document)),
                Err(error) => {
                    let failure = failure(&error);
                    if self.stop_on_timeouts && extractor_timed_out(&error) {
                        self.timed_out(id, index, &failure);
                    }
                    self.fail(id, commit, failure);
                }
            }
        }
        true
    }

    /// Records that `id` timed out on the `index`th revision, stopping it once
    /// that makes [`CONSECUTIVE_TIMEOUTS`] consecutive revisions.
    fn timed_out(&self, id: &str, index: usize, failure: &Value) {
        let mut timeouts = self.timeouts.lock().unwrap();
        let timeouts = timeouts.entry(id.to_owned()).or_default();
        timeouts.revisions.insert(index);
        timeouts
            .first
            .get_or_insert_with(|| failure["error"].as_str().unwrap_or_default().to_owned());
        timeouts.stopped |= consecutive(&timeouts.revisions, index) >= CONSECUTIVE_TIMEOUTS;
    }

    /// Whether `id` stopped on timeouts, recording `commit` as skipped for it if so.
    fn skipped(&self, id: &str, commit: &str) -> bool {
        let mut timeouts = self.timeouts.lock().unwrap();
        let Some(timeouts) = timeouts.get_mut(id).filter(|timeouts| timeouts.stopped) else {
            return false;
        };
        let error = format!("Skipped: it timed out on {CONSECUTIVE_TIMEOUTS} consecutive revisions before this one");
        let mut failures = self.failures.lock().unwrap();
        if failures
            .insert((id.to_owned(), commit.to_owned()), json!({"error": error, "skipped": true}))
            .is_none()
        {
            timeouts.skipped += 1;
        }
        true
    }

    /// Reports the row of each projection that stopped on timeouts again, as `timedOut`.
    fn report_timeouts(&self, on_row: &(dyn Fn(Value) + Sync)) {
        let timeouts = self.timeouts.lock().unwrap();
        for (id, definition) in &self.prepared {
            let Some(timeouts) = timeouts.get(id).filter(|timeouts| timeouts.stopped) else {
                continue;
            };
            let skipped = timeouts.skipped;
            on_row(json!({
                "projection": id, "status": "timedOut",
                "requiresTrust": crate::extractors::requires_trust(&definition.definition),
                "timeouts": timeouts.revisions.len(), "skipped": skipped,
                "error": format!(
                    "It timed out on {CONSECUTIVE_TIMEOUTS} consecutive revisions, so its other {skipped} {} skipped. The first: {}",
                    if skipped == 1 { "was" } else { "were" },
                    timeouts.first.as_deref().unwrap_or_default()
                ),
            }));
        }
    }

    fn fail(&self, id: &str, commit: &str, error: Value) {
        self.failures.lock().unwrap().insert((id.to_owned(), commit.to_owned()), error);
    }

    fn extraction(&self, id: &str, prepared: &Prepared, commit: &str) -> Result<Arc<Value>, Value> {
        if let Some(error) = self.failures.lock().unwrap().get(&(id.to_owned(), commit.to_owned())) {
            return Err(error.clone());
        }
        self.cache
            .get(&self.key(prepared, commit))
            .ok_or_else(|| json!({"error": "Not extracted"}))
    }

    /// Marks `commit` done and reports the cells of every change it
    /// completes, each change once.
    fn emit(&self, commit: &str) {
        let finished = {
            let mut done = self.done.lock().unwrap();
            done.insert(commit.to_owned());
            done.clone()
        };
        for (index, change) in self.changes.iter().enumerate() {
            if !(finished.contains(&change.before) && finished.contains(&change.after)) {
                continue;
            }
            if !self.emitted.lock().unwrap().insert(index) {
                continue;
            }
            for (id, definition) in &self.prepared {
                (self.on_cell)(self.cell(id, definition, change));
            }
        }
    }

    /// One projection on one change: its comparison, or why it failed.
    fn cell(&self, id: &str, definition: &Prepared, change: &Change) -> Cell {
        let base = json!({"projection": id, "before": change.before, "after": change.after});
        let (before, after) = match (
            self.extraction(id, definition, &change.before),
            self.extraction(id, definition, &change.after),
        ) {
            (Ok(before), Ok(after)) => (before, after),
            (before, after) => return failed(base, either(before.err(), after.err())),
        };
        if let Some(error) = absent(&self.project, &before, &after) {
            return failed(base, json!({"error": error}));
        }
        match artifact::compare_extractions_with(&before, &after, definition.rules.as_deref()) {
            Ok(comparison) => {
                let versions = version_only(&comparison, &before, &after);
                let mut cell = compared(base, comparison);
                if versions {
                    cell.value["versionOnly"] = json!(true);
                }
                cell
            }
            Err(error) => failed(base, json!({"error": format!("{error:#}")})),
        }
    }
}

/// Why a change can't show a projection whose declared inputs exist at neither of its revisions nor in `project`, the
/// working tree: they name nothing in this repository (a template's placeholder project, say), so every change would
/// read as unchanged. An input only the older revisions lack (added since) is just absent there.
pub(super) fn absent(project: &std::path::Path, before: &Value, after: &Value) -> Option<String> {
    let later = artifact::missing_inputs(after);
    let absent: Vec<String> = artifact::missing_inputs(before)
        .into_iter()
        .filter(|input| {
            later.contains(input) && !input.contains(['*', '?', '[']) && std::fs::symlink_metadata(project.join(input)).is_err()
        })
        .collect();
    (!absent.is_empty()).then(|| {
        format!(
            "Declared {} {} {} exist in the working tree or at either revision. Fix the projection's inputs",
            if absent.len() == 1 { "input" } else { "inputs" },
            absent
                .iter()
                .map(|input| crate::runtime::code(input))
                .collect::<Vec<_>>()
                .join(", "),
            if absent.len() == 1 { "doesn't" } else { "don't" },
        )
    })
}

fn compared(mut value: Value, comparison: Value) -> Cell {
    let changes = comparison["comparison"]["changes"].as_array().map_or(0, Vec::len);
    let steps = comparison["comparison"]["steps"].as_array().map_or(0, Vec::len);
    value["status"] = json!(crate::runtime::changed(&comparison));
    value["changes"] = json!(changes);
    value["steps"] = json!(steps);
    value["items"] = json!(drawn(&comparison));
    value["counts"] = counts(&comparison);
    Cell {
        value,
        comparison: (changes > 0).then(|| Arc::new(comparison)),
    }
}

/// The items a comparison's picture draws: those of either side, each once.
pub(super) fn drawn(comparison: &Value) -> usize {
    let mut ids = std::collections::HashSet::new();
    for side in ["before", "after"] {
        for (collection, items) in comparison[side]["extraction"].as_object().into_iter().flatten() {
            for id in items.as_array().into_iter().flatten().filter_map(|item| item["id"].as_str()) {
                ids.insert((collection.as_str(), id));
            }
        }
    }
    ids.len()
}

/// Whether every change a comparison found only moved version strings, as a
/// dependency or action bump does (`v4` to `v5`, `1.2.3` to `1.3.0`, one
/// pinned commit to another): items modified, none added, removed or renamed,
/// and each the same once its versions are masked.
pub(super) fn version_only(comparison: &Value, before: &Value, after: &Value) -> bool {
    let Some(changes) = comparison["comparison"]["changes"].as_array().filter(|changes| !changes.is_empty()) else {
        return false;
    };
    fn item<'a>(document: &'a Value, change: &Value, side: &str) -> Option<&'a Value> {
        let id = change[side][0].as_str()?;
        let collection = change["collection"].as_str()?;
        document["extraction"][collection].as_array()?.iter().find(|item| item["id"] == id)
    }
    changes.iter().all(|change| {
        change["status"] == "modified"
            && matches!(
                (item(before, change, "before"), item(after, change, "after")),
                (Some(old), Some(new)) if masked(old) == masked(new)
            )
    })
}

/// An item with every version-like string masked and its evidence left out.
fn masked(item: &Value) -> Value {
    static VERSION: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        // A commit or digest only as a whole value or after `@` (a pinned action or image), not any hash in text.
        regex::Regex::new(r"^[0-9a-f]{40}$|^[0-9a-f]{64}$|@(?:sha256:)?[0-9a-f]{40,64}\b|\bv?\d+(?:\.\d+)+(?:[-+][0-9A-Za-z.-]+)?|\bv\d+\b")
            .expect("a valid pattern")
    });
    match item {
        Value::String(text) => Value::String(VERSION.replace_all(text, "<version>").into_owned()),
        Value::Array(items) => Value::Array(items.iter().map(masked).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .filter(|(key, _)| key.as_str() != "evidence")
                .map(|(key, value)| (key.clone(), masked(value)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// A failed cell: `error`, `reason` and `stderr` when the extractor wrote
/// some, and `skipped` when its projection stopped on timeouts before
/// extracting it.
fn failed(mut value: Value, failure: Value) -> Cell {
    value["status"] = json!("failed");
    value["error"] = failure["error"].clone();
    for field in ["reason", "stderr"] {
        if failure[field].is_string() {
            value[field] = failure[field].clone();
        }
    }
    if failure["skipped"] == true {
        value["skipped"] = json!(true);
    }
    Cell { value, comparison: None }
}

/// What happened to a projection whose row isn't `ready`, in words.
pub(super) fn outcome(row: &Value) -> &'static str {
    if row["status"] == "timedOut" { "timed out" } else { "skipped" }
}

/// One projection's timeouts in a sweep that stops on them.
#[derive(Default)]
struct Timeouts {
    /// The revisions, by index, its extraction timed out on.
    revisions: BTreeSet<usize>,
    /// Why it first timed out.
    first: Option<String>,
    /// Whether it timed out on [`CONSECUTIVE_TIMEOUTS`] consecutive revisions, so the rest are skipped.
    stopped: bool,
    /// Revisions skipped once it stopped.
    skipped: usize,
}

/// Whether an extraction failed because its extractor ran past its
/// `execution.timeoutMs`, not because Git, which has its own deadline, did
/// while materializing the revision.
pub(super) fn extractor_timed_out(error: &anyhow::Error) -> bool {
    error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<crate::runtime::ProcessFailure>())
        .any(|failure| failure.timed_out() && !failure.is_git())
}

/// Why a change failed when either of its revisions did: the first failure,
/// marked `skipped` when either revision was skipped (workers finish
/// revisions out of order, so one side can time out and the other be skipped).
pub(super) fn either(before: Option<Value>, after: Option<Value>) -> Value {
    let skipped = [&before, &after]
        .into_iter()
        .any(|failure| failure.as_ref().is_some_and(|failure| failure["skipped"] == true));
    let mut failure = before.or(after).unwrap_or_else(|| json!({"error": "Not extracted"}));
    if skipped {
        failure["skipped"] = json!(true);
    }
    failure
}

/// How many consecutive revisions in `revisions` run through `index`.
pub(super) fn consecutive(revisions: &BTreeSet<usize>, index: usize) -> usize {
    if !revisions.contains(&index) {
        return 0;
    }
    let before = (1..=index).take_while(|step| revisions.contains(&(index - step))).count();
    let after = (1..).take_while(|step| revisions.contains(&(index + step))).count();
    before + 1 + after
}

/// Bytes of an extractor's stderr a failed cell keeps: the end, where the error usually is.
pub(super) const STDERR_TAIL: usize = 2048;

/// Why an extraction failed: `{error, reason?, stderr?}`, with the tail of the
/// extractor's stderr and the reason a summary gives. When the extractor exited unsuccessfully, `error` is
/// in its own words if it said any (a traceback's last line, say) rather than
/// only how it exited; a timeout, cancellation or output limit keeps the
/// runner's reason, which stderr written before it doesn't explain.
pub(super) fn failure(error: &anyhow::Error) -> Value {
    let report = crate::diagnostics::report(error);
    let exited = error
        .chain()
        .find_map(|cause| cause.downcast_ref::<crate::runtime::ProcessFailure>())
        .is_some_and(|failure| !failure.timed_out() && failure.message().contains(" exited with "));
    let reason = if exited {
        crate::runtime::diagnostic(error)["message"].clone()
    } else {
        report["message"].clone()
    };
    let mut failure = json!({"error": reason});
    if let Some(stderr) = report["stderr"].as_str().map(str::trim_end).filter(|stderr| !stderr.is_empty()) {
        // The first error can come before the tail a cell keeps, so the reason is chosen from all of it; a timeout,
        // cancellation or output limit is the reason itself.
        failure["reason"] = if exited {
            json!(super::failure_reason(&json!({"error": failure["error"], "stderr": stderr})))
        } else {
            failure["error"].clone()
        };
        failure["stderr"] = json!(tail(stderr, STDERR_TAIL));
    }
    failure
}

/// The last `limit` bytes of `text` at most, from a character boundary,
/// marked with `…` when cut.
pub(super) fn tail(text: &str, limit: usize) -> String {
    if text.len() <= limit {
        return text.to_owned();
    }
    let mut start = text.len() - limit;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    format!("…{}", &text[start..])
}

fn counts(comparison: &Value) -> Value {
    let mut counts = serde_json::Map::new();
    for change in comparison["comparison"]["changes"].as_array().into_iter().flatten() {
        let status = change["status"].as_str().unwrap_or("modified").to_owned();
        let entry = counts.entry(status).or_insert(json!(0));
        *entry = json!(entry.as_u64().unwrap_or(0) + 1);
    }
    Value::Object(counts)
}
