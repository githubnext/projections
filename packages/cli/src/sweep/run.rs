//! Running a sweep: each projection's working-tree definition prepared once,
//! a bounded pool of workers extracting every revision the changes name into
//! the shared cache, and each change's cells reported as soon as both of its
//! revisions are done.

use super::{Cache, Cell, Change, Request};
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
/// cells: `{projection, before, after, status: "changed"|"unchanged"|"failed", changes, steps, counts, error?, stderr?,
/// versionOnly?, bot?}`, `stderr` being the end of a failed extractor's stderr, `versionOnly` marking a change that
/// only moved versions ([`version_only`]) and `bot` one a bot made ([`super::bots`]).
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
        changes: &request.changes,
        cache: request.cache,
        prepared,
        commits,
        trees,
        failures: Mutex::new(HashMap::new()),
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
    .context("The sweep failed")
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
    changes: &'a [Change],
    cache: &'a Cache,
    prepared: Vec<(String, Prepared)>,
    /// The revisions to extract, in order.
    commits: Vec<String>,
    /// Each revision's Git tree.
    trees: HashMap<String, String>,
    /// Failures by (projection, commit), for this sweep only: `{error, stderr?}`.
    failures: Mutex<HashMap<(String, String), Value>>,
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
            if !self.extract(commit) {
                return Ok(());
            }
            self.emit(commit);
        }
    }

    /// Extracts `commit` for every projection the cache lacks it for,
    /// recording failures. False when the sweep was cancelled meanwhile.
    fn extract(&self, commit: &str) -> bool {
        let missing: Vec<&(String, Prepared)> = self
            .prepared
            .iter()
            .filter(|(_, definition)| self.cache.get(&self.key(definition, commit)).is_none())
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
            match local.detached().extract_captured(&captured, definition) {
                Ok(document) => self.cache.insert(self.key(definition, commit), Arc::new(document)),
                Err(error) => self.fail(id, commit, failure(&error)),
            }
        }
        true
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
        let mut base = json!({"projection": id, "before": change.before, "after": change.after});
        if change.bot {
            base["bot"] = json!(true);
        }
        let (before, after) = match (
            self.extraction(id, definition, &change.before),
            self.extraction(id, definition, &change.after),
        ) {
            (Ok(before), Ok(after)) => (before, after),
            (Err(error), _) | (_, Err(error)) => return failed(base, error),
        };
        match artifact::compare_extractions_with(&before, &after, definition.rules.as_deref()) {
            Ok(comparison) => {
                let versions =
                    Versioning::of(&definition.definition).is_some_and(|versioning| version_only(versioning, &comparison, &before, &after));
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

fn compared(mut value: Value, comparison: Value) -> Cell {
    let changes = comparison["comparison"]["changes"].as_array().map_or(0, Vec::len);
    let steps = comparison["comparison"]["steps"].as_array().map_or(0, Vec::len);
    value["status"] = json!(crate::runtime::changed(&comparison));
    value["changes"] = json!(changes);
    value["steps"] = json!(steps);
    value["counts"] = counts(&comparison);
    Cell {
        value,
        comparison: (changes > 0).then(|| Arc::new(comparison)),
    }
}

/// How a dependency-like projection's items carry versions, the only projections whose changes can be version-only.
/// It is told by the definition's renderer, which says what its items are: `dependencies` (packages and the
/// dependencies between them, each with its `version`) or `github-actions` (jobs and the actions, reusable
/// workflows and images they pin). Any other projection, a custom one whose items happen to carry versions
/// included, is never version-only: a version there is what it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Versioning {
    Dependencies,
    Actions,
}

impl Versioning {
    pub(super) fn of(definition: &Value) -> Option<Self> {
        match definition["renderer"].as_str()? {
            "dependencies" => Some(Self::Dependencies),
            "github-actions" => Some(Self::Actions),
            _ => None,
        }
    }

    /// The data fields that hold an item's version, at any depth.
    fn attributes(self) -> &'static [&'static str] {
        match self {
            // A package's version, a declaration's range and the version it resolved to, a pinned revision.
            Self::Dependencies => &["version", "resolved", "revision"],
            // An action's ref, a reusable workflow's `@ref`, an image's tag or digest.
            Self::Actions => &["ref", "uses", "image"],
        }
    }
}

/// Entity kinds a dependency graph starts from besides workspace members: projects and their target frameworks,
/// and Swift packages' targets and products. Keep with the dependencies renderer's (`rootKinds` in
/// packages/renderers/graph/src/dependencies/kinds.ts).
const ROOT_KINDS: &[&str] = &["project", "target-framework", "target", "product"];
/// Relationship kinds that record membership rather than a dependency: NuGet's `resolved`.
const MEMBERSHIP_KINDS: &[&str] = &["resolved"];

/// Whether every change a comparison found only moved versions, as a dependency or action bump does (`v4` to `v5`,
/// `1.2.3` to `1.3.0`, one pinned commit to another), for a projection that carries versions as `versioning` says.
///
/// Every modified item must be the same once its version attributes are masked (and its label, where the label is
/// its version, as a dependency's declared range is). In a dependency graph, packages installed only transitively
/// and the dependencies between them may also be added or removed, as a lockfile's churn adds and drops them; but a
/// direct dependency (one a workspace member, project or target declares) added or removed, or a workspace member
/// added, removed or changed other than in its own version, is a real change.
pub(super) fn version_only(versioning: Versioning, comparison: &Value, before: &Value, after: &Value) -> bool {
    let Some(changes) = comparison["comparison"]["changes"].as_array().filter(|changes| !changes.is_empty()) else {
        return false;
    };
    changes.iter().all(|change| {
        let old = item(before, change, "before");
        let new = item(after, change, "after");
        match change["status"].as_str() {
            Some("modified") => matches!(
                (old, new),
                (Some(old), Some(new)) if masked(versioning, old) == masked(versioning, new)
            ),
            Some("added") if versioning == Versioning::Dependencies => {
                new.is_some_and(|new| transitive(after, change["collection"].as_str(), new))
            }
            Some("removed") if versioning == Versioning::Dependencies => {
                old.is_some_and(|old| transitive(before, change["collection"].as_str(), old))
            }
            _ => false,
        }
    })
}

/// A changed item on one side of a comparison.
fn item<'a>(document: &'a Value, change: &Value, side: &str) -> Option<&'a Value> {
    let id = change[side][0].as_str()?;
    let collection = change["collection"].as_str()?;
    document["extraction"][collection].as_array()?.iter().find(|item| item["id"] == id)
}

/// Whether a dependency graph's entity is a root: a workspace member, or a project, framework or target.
fn root(entity: &Value) -> bool {
    entity["data"]["workspaceMember"] == true || entity["kind"].as_str().is_some_and(|kind| ROOT_KINDS.contains(&kind))
}

/// Whether a dependency graph's item is only transitive: a package that isn't a root, or a dependency (or membership)
/// that no root declares.
fn transitive(document: &Value, collection: Option<&str>, item: &Value) -> bool {
    match collection {
        Some("entities") => !root(item),
        Some("relationships") => {
            item["kind"].as_str().is_some_and(|kind| MEMBERSHIP_KINDS.contains(&kind))
                || document["extraction"]["entities"]
                    .as_array()
                    .and_then(|entities| entities.iter().find(|entity| entity["id"] == item["from"]))
                    .is_some_and(|from| !root(from))
        }
        _ => false,
    }
}

/// An item with the versions in its version attributes masked (and its label, where its label is its version), and
/// its evidence left out.
fn masked(versioning: Versioning, item: &Value) -> Value {
    let mut item = item.clone();
    let Some(fields) = item.as_object_mut() else {
        return item;
    };
    fields.remove("evidence");
    let version = fields.get("data").and_then(|data| data["version"].as_str()).map(str::to_owned);
    if version.is_some() && fields.get("label").and_then(Value::as_str) == version.as_deref() {
        fields.insert("label".to_owned(), mask(&fields["label"]));
    }
    if let Some(data) = fields.get_mut("data") {
        mask_attributes(versioning.attributes(), data);
    }
    item
}

/// Masks every version attribute's value, at any depth.
fn mask_attributes(attributes: &[&str], value: &mut Value) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields.iter_mut() {
                if attributes.contains(&key.as_str()) {
                    *value = mask(value);
                } else {
                    mask_attributes(attributes, value);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| mask_attributes(attributes, item)),
        _ => {}
    }
}

/// A version attribute's value with every version-like string in it masked.
fn mask(value: &Value) -> Value {
    static VERSION: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        // A commit or digest only as a whole value or after `@` (a pinned action or image), not any hash in text.
        regex::Regex::new(r"^[0-9a-f]{40}$|^[0-9a-f]{64}$|@(?:sha256:)?[0-9a-f]{40,64}\b|\bv?\d+(?:\.\d+)+(?:[-+][0-9A-Za-z.-]+)?|\bv\d+\b")
            .expect("a valid pattern")
    });
    match value {
        Value::String(text) => Value::String(VERSION.replace_all(text, "<version>").into_owned()),
        Value::Array(items) => Value::Array(items.iter().map(mask).collect()),
        Value::Object(fields) => Value::Object(fields.iter().map(|(key, value)| (key.clone(), mask(value))).collect()),
        other => other.clone(),
    }
}

/// A failed cell: `error`, and `stderr` when the extractor wrote some.
fn failed(mut value: Value, failure: Value) -> Cell {
    value["status"] = json!("failed");
    value["error"] = failure["error"].clone();
    if failure["stderr"].is_string() {
        value["stderr"] = failure["stderr"].clone();
    }
    Cell { value, comparison: None }
}

/// Bytes of an extractor's stderr a failed cell keeps: the end, where the error usually is.
pub(super) const STDERR_TAIL: usize = 2048;

/// Why an extraction failed: `{error, stderr?}`, with the tail of the
/// extractor's stderr. When the extractor exited unsuccessfully, `error` is
/// in its own words if it said any (a traceback's last line, say) rather than
/// only how it exited; a timeout, cancellation or output limit keeps the
/// runner's reason, which stderr written before it doesn't explain.
fn failure(error: &anyhow::Error) -> Value {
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
