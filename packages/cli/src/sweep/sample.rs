//! Each projection's own sample of a sweep's window. A projection whose files a change doesn't touch can't change on
//! it, so rather than every projection sweeping the same changes, each samples its changes from those of the window
//! that touch its files, read from Git (`git log --name-only`) without extracting anything. Its signal then combines
//! how often changes touch it (its touch rate) with how often its sampled changes changed it.
//!
//! What a projection reads ([`footprint`]): the paths its definition's `execution.scope` names, which are all its
//! extractor is given; else, for an extractor that reads only what its inputs name, those: one workflow
//! (`github-actions-jobs`) or one Go module (`go-dependencies`). Anything
//! else may read anywhere in the repository (an API that re-exports another project's, say), so every change touches
//! it. A candidate's project (`basis.project`) only ranks it for [`crate::explore::cap`] ([`touches`]): it isn't all
//! an extractor may read.

use super::{Change, MAX_LAST, Window, spread, window};
use crate::runtime::Runner;
use anyhow::Result;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

/// Changes of a window read for their files at most: a larger window is read at this many changes spread across it.
pub const MAX_POOL: usize = 5000;

/// The changes a sweep samples from, newest first, and the files each one touched (relative to the repository).
#[derive(Clone, Debug, Default)]
pub struct Pool {
    pub commits: Vec<String>,
    pub files: Vec<Vec<String>>,
    /// How many changes the window holds: more than `commits` when it held more than [`MAX_POOL`].
    pub held: usize,
}

/// The pool for a sweep of `last` changes: with `since`, every first-parent change since it starts (at most
/// [`MAX_POOL`], spread across it); else the last `last`.
pub fn pool(runner: &Runner, root: &Path, last: usize, since: Option<&Window>) -> Result<Pool> {
    let commits = match since {
        Some(since) => window::window(runner, root, since)?,
        None => {
            let count = last.clamp(1, MAX_LAST).to_string();
            let text = runner.git_text(root, &["rev-list", "--first-parent", "--parents", "--max-count", &count, "HEAD"])?;
            window::with_parents(&text)
        }
    };
    let held = commits.len();
    let commits = spread_to(commits, MAX_POOL);
    let files = files(runner, root, &commits)?;
    Ok(Pool { commits, files, held })
}

/// `items` spread to `count` at most, like [`spread`] but past [`MAX_LAST`].
fn spread_to<T>(items: Vec<T>, count: usize) -> Vec<T> {
    if items.len() <= count {
        return items;
    }
    let span = items.len() - 1;
    let picked: std::collections::BTreeSet<usize> = (0..count).map(|index| (index * span + (count - 1) / 2) / (count - 1)).collect();
    items
        .into_iter()
        .enumerate()
        .filter(|(index, _)| picked.contains(index))
        .map(|(_, item)| item)
        .collect()
}

impl Pool {
    /// The files each change touched relative to the project, those outside it left out.
    pub fn project_files(&self) -> Vec<Vec<String>> {
        let prefix = crate::project::prefix();
        self.files
            .iter()
            .map(|files| {
                files
                    .iter()
                    .filter_map(|path| match prefix {
                        "" => Some(path.clone()),
                        prefix => path.strip_prefix(&format!("{prefix}/")).map(str::to_owned),
                    })
                    .collect()
            })
            .collect()
    }
}

/// The files each of `commits` changed, compared with its first parent, relative to the repository, in their order.
/// The commits go on standard input, so any number fits.
fn files(runner: &Runner, root: &Path, commits: &[String]) -> Result<Vec<Vec<String>>> {
    if commits.is_empty() {
        return Ok(Vec::new());
    }
    let input: String = commits.iter().map(|commit| format!("{commit}\n")).collect();
    let listed = runner.git(
        root,
        &[
            "log",
            "--stdin",
            "--no-walk=unsorted",
            "--diff-merges=first-parent",
            "--name-only",
            "--no-renames",
            "-z",
            "--format=/%H",
        ],
        Some(input.as_bytes()),
        256 * 1024 * 1024,
    )?;
    let mut by_commit = parse_files(&listed);
    Ok(commits.iter().map(|commit| by_commit.remove(commit).unwrap_or_default()).collect())
}

/// The files of each commit `git log -z --name-only --format=/%H` lists, by commit. Every field ends in NUL, which no
/// path holds: a commit's is `/` and its hash (a path in the repository never starts with `/`), and its first path
/// follows the newline Git puts after it.
pub(super) fn parse_files(listed: &[u8]) -> HashMap<String, Vec<String>> {
    let mut by_commit: HashMap<String, Vec<String>> = HashMap::new();
    let mut current: Option<(String, bool)> = None;
    for field in listed.split(|byte| *byte == 0) {
        if let Some(hash) = field
            .strip_prefix(b"/")
            .filter(|hash| hash.len() >= 40 && hash.iter().all(u8::is_ascii_hexdigit))
        {
            let commit = String::from_utf8_lossy(hash).into_owned();
            by_commit.entry(commit.clone()).or_default();
            current = Some((commit, true));
            continue;
        }
        let Some((commit, first)) = current.as_mut() else { continue };
        let field = if *first {
            field.strip_prefix(b"\n").unwrap_or(field)
        } else {
            field
        };
        *first = false;
        if !field.is_empty() {
            by_commit
                .entry(commit.clone())
                .or_default()
                .push(String::from_utf8_lossy(field).into_owned());
        }
    }
    by_commit
}

/// The directory (or file) a candidate reads: its project, else the one file it reads. `None` for a candidate of the
/// whole repository.
pub fn scope(candidate: &Value) -> Option<&str> {
    let basis = &candidate["basis"];
    basis["project"].as_str().or_else(|| basis["file"].as_str())
}

/// Whether `path` is `scope` or within it; the empty scope (the root) holds everything.
pub fn within(path: &str, scope: &str) -> bool {
    scope.is_empty() || path == scope || path.strip_prefix(scope).is_some_and(|rest| rest.starts_with('/'))
}

/// Which of the changes `changed` (each one's files) touch each candidate that reads a project or a file, by its ID,
/// and by the ID of the definition that adopted it. A file counts only for the innermost project among its extractor's
/// candidates: a nested project's change isn't the one around it's.
pub fn touches(candidates: &[Value], changed: &[Vec<String>]) -> HashMap<String, Vec<bool>> {
    let mut by_extractor = BTreeMap::<&str, Vec<&Value>>::new();
    for candidate in candidates.iter().filter(|candidate| scope(candidate).is_some()) {
        by_extractor
            .entry(candidate["extractor"].as_str().unwrap_or_default())
            .or_default()
            .push(candidate);
    }
    let mut touched = HashMap::new();
    for group in by_extractor.into_values() {
        let scopes: Vec<&str> = group.iter().filter_map(|candidate| scope(candidate)).collect();
        let mut hits = vec![Vec::with_capacity(changed.len()); group.len()];
        for files in changed {
            let mut hit = vec![false; group.len()];
            for file in files {
                let innermost = scopes.iter().filter(|scope| within(file, scope)).map(|scope| scope.len()).max();
                for (index, scope) in scopes.iter().enumerate() {
                    if innermost == Some(scope.len()) && within(file, scope) {
                        hit[index] = true;
                    }
                }
            }
            for (mine, hit) in hits.iter_mut().zip(hit) {
                mine.push(hit);
            }
        }
        for (candidate, hits) in group.into_iter().zip(hits) {
            if let Some(adopted) = candidate["adopted"].as_str() {
                touched.insert(adopted.to_owned(), hits.clone());
            }
            touched.insert(candidate["id"].as_str().unwrap_or_default().to_owned(), hits);
        }
    }
    touched
}

/// The paths, relative to the repository, a projection of `definition` reads when it reads only part of the
/// repository: its `execution.scope`, else what the inputs of an extractor that reads only those name ([`inputs_read`]).
/// `None` when it may read anywhere: Python dependencies, say, follow a requirements file's `-r` includes out of its
/// project, and an extractor that discovers its files reads wherever they are.
pub fn footprint(definition: &Value) -> Option<Vec<String>> {
    let relative = match crate::runtime::definition_scope(definition) {
        Some(scope) => scope,
        None => inputs_read(definition["extractor"].as_str()?, &definition["inputs"])?,
    };
    relative.iter().map(|path| crate::project::resolve(path).ok()).collect()
}

/// What a built-in extractor reads, by the project-relative paths its `inputs` name, when it reads nothing else: a
/// workflow; a Go module's `go.mod`, a Mix project's (or umbrella's) directory, a Bundler lockfile; an OpenAPI document
/// (it doesn't follow `$ref`s into other files); declared Prisma schema files or folders; and a Rails application's
/// directory, around its declared schema or routes (it reads their inflections and configuration beside them).
fn inputs_read(extractor: &str, inputs: &Value) -> Option<Vec<String>> {
    let text = |name: &str| inputs[name].as_str().map(str::to_owned);
    let texts = |names: &[&str]| -> Vec<String> {
        names
            .iter()
            .flat_map(|name| match &inputs[*name] {
                Value::String(path) => vec![path.clone()],
                Value::Array(paths) => paths.iter().filter_map(|path| path.as_str().map(str::to_owned)).collect(),
                _ => Vec::new(),
            })
            .collect()
    };
    // The application directory a Rails file in `config/` or `db/` belongs to.
    let application = |path: String| {
        let mut parts: Vec<&str> = path.trim_end_matches('/').split('/').collect();
        parts.truncate(parts.len().saturating_sub(2));
        if parts.is_empty() { ".".to_owned() } else { parts.join("/") }
    };
    let paths = match extractor {
        "github-actions-jobs" => vec![text("workflowPath")?],
        "go-dependencies" => vec![text("module").unwrap_or_else(|| ".".to_owned())],
        "mix-dependencies" => vec![text("root").unwrap_or_else(|| ".".to_owned())],
        "bundler-dependencies" => {
            text("lockfile").map_or_else(|| vec!["Gemfile.lock".to_owned(), "gems.locked".to_owned()], |path| vec![path])
        }
        "openapi-spec" => vec![text("document")?],
        "prisma-schema" => texts(&["schema", "schemas", "snapshot"]),
        "rails-schema" | "rails-routes" => {
            let declared = texts(&[if extractor == "rails-schema" { "schema" } else { "routes" }]);
            if declared.is_empty() {
                return None;
            }
            declared.into_iter().map(application).chain(texts(&["inflections"])).collect()
        }
        _ => return None,
    };
    // Without them, it discovers its files, wherever they are.
    (!paths.is_empty()).then_some(paths)
}

/// Which changes of `pool` touch what each of `ids` reads ([`footprint`]), by the working tree's definition of it
/// among `definitions`, else the definition its candidate among `candidates` would write. One that may read anywhere
/// is touched by every change.
pub fn touching(pool: &Pool, ids: &[String], candidates: &[Value], definitions: &[Value]) -> HashMap<String, Vec<bool>> {
    ids.iter()
        .map(|id| {
            let definition = definitions.iter().find(|definition| definition["id"] == id.as_str()).or_else(|| {
                candidates
                    .iter()
                    .find(|candidate| candidate["id"] == id.as_str())
                    .map(|candidate| &candidate["definition"])
            });
            let hits = match definition.and_then(footprint) {
                Some(paths) => pool
                    .files
                    .iter()
                    .map(|files| files.iter().any(|file| paths.iter().any(|path| within(file, path))))
                    .collect(),
                None => vec![true; pool.commits.len()],
            };
            (id.clone(), hits)
        })
        .collect()
}

/// One projection's sample: the changes it sweeps (their commits, newest first) and how many of the pool's touch it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sample {
    pub commits: Vec<String>,
    pub touching: usize,
}

/// Each projection's sample of a sweep's pool, and how many changes that pool holds.
#[derive(Clone, Debug, Default)]
pub struct Sampling {
    /// The changes sampled from: those the window holds, or the last `--last`.
    pub window: usize,
    pub samples: BTreeMap<String, Sample>,
}

/// How often changes touch a projection: `touching` of the `window`'s changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Touch {
    pub touching: usize,
    pub window: usize,
}

impl Sampling {
    /// Samples `last` of the changes of `pool` that touch each projection (`touched`, by ID), spread across them.
    pub fn new(pool: &Pool, touched: &HashMap<String, Vec<bool>>, last: usize) -> Self {
        let samples = touched
            .iter()
            .map(|(id, hits)| {
                let touching: Vec<String> = pool
                    .commits
                    .iter()
                    .zip(hits)
                    .filter(|(_, hit)| **hit)
                    .map(|(commit, _)| commit.clone())
                    .collect();
                let count = touching.len();
                let commits = if count == 0 { Vec::new() } else { spread(touching, last) };
                (id.clone(), Sample { commits, touching: count })
            })
            .collect();
        Self {
            window: pool.commits.len(),
            samples,
        }
    }

    /// Every sampled change's commit, newest first (the pool's order), each once.
    pub fn commits(&self, pool: &Pool) -> Vec<String> {
        let sampled: std::collections::HashSet<&String> = self.samples.values().flat_map(|sample| &sample.commits).collect();
        pool.commits.iter().filter(|commit| sampled.contains(commit)).cloned().collect()
    }

    /// Whether `id` samples the change into `after`: a projection without a sample samples every change.
    pub fn includes(&self, id: &str, after: &str) -> bool {
        self.samples
            .get(id)
            .is_none_or(|sample| sample.commits.iter().any(|commit| commit == after))
    }

    /// How many changes `id` samples, given the sweep's `changes`.
    pub fn sampled(&self, id: &str, changes: &[Change]) -> usize {
        self.samples.get(id).map_or(changes.len(), |sample| sample.commits.len())
    }

    pub fn touch(&self, id: &str) -> Option<Touch> {
        self.samples.get(id).map(|sample| Touch {
            touching: sample.touching,
            window: self.window,
        })
    }

    /// `row` with how many changes its projection `sampled` of those `touching` its files, when it has a sample.
    pub fn annotate(&self, mut row: Value) -> Value {
        if let Some(sample) = row["projection"].as_str().and_then(|id| self.samples.get(id)) {
            row["sampled"] = json!(sample.commits.len());
            row["touching"] = json!(sample.touching);
        }
        row
    }
}

impl Sampling {
    /// The changes `id` sampled from the changes `pool` describes ([`describe`]), in words: the pool itself, `the 20
    /// changes sampled from` it, or `the 5 changes sampled from the 49 of` it `that touched its files`.
    pub fn span(&self, id: &str, pool: &str) -> String {
        let plural = |count: usize| if count == 1 { "change" } else { "changes" };
        let Some(sample) = self.samples.get(id) else {
            return pool.to_owned();
        };
        let sampled = sample.commits.len();
        if sample.touching < self.window {
            format!(
                "the {sampled} {} sampled from the {} of {pool} that touched its files",
                plural(sampled),
                sample.touching
            )
        } else if sampled < self.window {
            format!("the {sampled} {} sampled from {pool}", plural(sampled))
        } else {
            pool.to_owned()
        }
    }
}

/// The changes of `pool` in words: `the last 20 changes`, or with a window `the 1975 changes since
/// 2026-11-06T00:00:00Z (--since 30d)`, `the 5000 changes spread across the 12000 since …` when it held more.
pub fn describe(pool: &Pool, window: Option<&Window>) -> String {
    let plural = |count: usize| if count == 1 { "change" } else { "changes" };
    let read = pool.commits.len();
    match window {
        Some(window) if pool.held > read => format!(
            "the {read} {} spread across the {} since {}",
            plural(read),
            pool.held,
            window.describe()
        ),
        Some(window) => format!("the {} {} since {}", pool.held, plural(pool.held), window.describe()),
        None => format!("the last {read} {}", plural(read)),
    }
}

/// `sampled N of M touching`, said of a row that has a sample.
pub fn sampled_text(row: &Value) -> Option<String> {
    Some(format!(
        "sampled {} of {} touching",
        row["sampled"].as_u64()?,
        row["touching"].as_u64()?
    ))
}

/// Every change of `pool` some projection samples, newest first, read in full.
pub fn changes(runner: &Runner, root: &Path, pool: &Pool, sampling: &Sampling) -> Result<Vec<Change>> {
    window::read(runner, root, &sampling.commits(pool))
}
