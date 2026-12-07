//! Each projection's own sample of a sweep's window. A projection whose files a change doesn't touch can't change on
//! it, so rather than every projection sweeping the same changes, each samples its changes from those of the window
//! that touch its files, read from Git (`git log --name-only`) without extracting anything. Its signal then combines
//! how often changes touch it (its touch rate) with how often its sampled changes changed it.
//!
//! What a projection reads ([`footprint`]): the paths its definition's `execution.scope` names, which are all its
//! extractor is given; else its relevance hints, the globs its definition's `relevance` names or, without them, its
//! built-in extractor's default for its inputs. Hints are soft: they never limit what an extractor reads, so a
//! projection sampled by them also sweeps a few of the changes that touch none of them ([`outside`]), and a hint too
//! narrow shows when one of those changes it. A projection with neither (a custom extractor, or a built-in that may
//! read any file) may read anywhere, so every change touches it. A candidate's project (`basis.project`) only ranks it
//! for [`crate::explore::cap`] ([`touches`]): it isn't all an extractor may read.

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

/// What a projection reads, relative to the repository, as far as a sweep can tell without extracting it.
#[derive(Clone, Debug)]
pub enum Footprint {
    /// Its `execution.scope`: all its extractor is given, so a change that touches none of these can't change it.
    Scope(Vec<String>),
    /// Its relevance hints: the files that likely change it, though it may read others.
    Hints(globset::GlobSet),
    /// It may read anywhere: every change touches it.
    Anywhere,
}

impl Footprint {
    /// Whether a change of `files` touches it.
    pub fn touched(&self, files: &[String]) -> bool {
        match self {
            Self::Scope(paths) => files.iter().any(|file| paths.iter().any(|path| within(file, path))),
            // A hint naming a directory holds everything in it.
            Self::Hints(hints) => files
                .iter()
                .any(|file| hints.is_match(file) || file.match_indices('/').any(|(at, _)| hints.is_match(&file[..at]))),
            Self::Anywhere => true,
        }
    }
}

/// What a projection of `definition` reads ([`Footprint`]): its `execution.scope`; else its relevance hints, the
/// definition's `relevance` or, without it, its built-in extractor's default for its inputs
/// ([`crate::extractors::relevance`]); else anywhere. Hints that leave the repository name nothing in it, and one
/// that holds the whole repository is no hint.
pub fn footprint(definition: &Value) -> Footprint {
    if let Some(scope) = crate::runtime::definition_scope(definition) {
        return scope
            .iter()
            .map(|path| crate::project::resolve(path).ok())
            .collect::<Option<Vec<String>>>()
            .map_or(Footprint::Anywhere, Footprint::Scope);
    }
    let hints = match definition["relevance"].as_array() {
        Some(hints) => hints.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
        None => crate::extractors::relevance(definition),
    };
    let hints: Vec<String> = hints.iter().filter_map(|hint| crate::project::resolve(hint).ok()).collect();
    if hints.is_empty() || hints.iter().any(|hint| hint.is_empty() || hint == "**") {
        return Footprint::Anywhere;
    }
    let mut set = globset::GlobSetBuilder::new();
    for hint in &hints {
        // A hint that isn't a glob names nothing; the definition's validation says why.
        if let Ok(glob) = globset::GlobBuilder::new(hint).literal_separator(true).build() {
            set.add(glob);
        }
    }
    set.build().map_or(Footprint::Anywhere, Footprint::Hints)
}

/// Which changes of a pool touch a projection, and whether they were told by its relevance hints.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Touched {
    /// Whether each change of the pool touches it, in the pool's order.
    pub hits: Vec<bool>,
    /// Whether its relevance hints told them ([`Footprint::Hints`]), so its sample also takes a few changes that
    /// touch none of them ([`outside`]).
    pub hinted: bool,
}

/// Which changes of `pool` touch what each of `ids` reads ([`footprint`]), by the working tree's definition of it
/// among `definitions`, else the definition its candidate among `candidates` would write. One that may read anywhere
/// is touched by every change.
pub fn touching(pool: &Pool, ids: &[String], candidates: &[Value], definitions: &[Value]) -> HashMap<String, Touched> {
    ids.iter()
        .map(|id| {
            let definition = definitions.iter().find(|definition| definition["id"] == id.as_str()).or_else(|| {
                candidates
                    .iter()
                    .find(|candidate| candidate["id"] == id.as_str())
                    .map(|candidate| &candidate["definition"])
            });
            let footprint = definition.map_or(Footprint::Anywhere, footprint);
            let touched = Touched {
                hits: pool.files.iter().map(|files| footprint.touched(files)).collect(),
                hinted: matches!(footprint, Footprint::Hints(_)),
            };
            (id.clone(), touched)
        })
        .collect()
}

/// How many of the changes that touch none of a projection's relevance hints it samples, given that it samples up to
/// `last` of those that touch them: one for every ten, at least one. Few enough to cost little, enough that a hint
/// too narrow shows.
pub fn outside(last: usize) -> usize {
    last.div_ceil(10).max(1)
}

/// One projection's sample: the changes it sweeps (their commits, newest first) and how many of the pool's touch it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sample {
    pub commits: Vec<String>,
    pub touching: usize,
    /// For a projection sampled by its relevance hints, the commits of `commits` that touch none of them ([`outside`]).
    pub outside: Option<Vec<String>>,
}

impl Sample {
    /// How many of its changes touch what it reads.
    pub fn sampled(&self) -> usize {
        self.commits.len() - self.outside.as_ref().map_or(0, Vec::len)
    }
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
    /// Samples `last` of the changes of `pool` that touch each projection (`touched`, by ID), spread across them; and,
    /// for one its relevance hints told, [`outside`] of those that touch none of them, spread across those.
    pub fn new(pool: &Pool, touched: &HashMap<String, Touched>, last: usize) -> Self {
        let samples = touched
            .iter()
            .map(|(id, touched)| {
                let (touching, untouched): (Vec<(&String, bool)>, Vec<(&String, bool)>) =
                    pool.commits.iter().zip(touched.hits.iter().copied()).partition(|(_, hit)| *hit);
                let count = touching.len();
                let commits = |changes: Vec<(&String, bool)>, most: usize| -> Vec<String> {
                    if changes.is_empty() {
                        return Vec::new();
                    }
                    spread(changes.into_iter().map(|(commit, _)| commit.clone()).collect(), most)
                };
                let mut sampled = commits(touching, last);
                let outside = touched.hinted.then(|| commits(untouched, outside(last)));
                if let Some(outside) = &outside {
                    sampled.extend(outside.iter().cloned());
                    // Newest first, the pool's order.
                    let order: HashMap<&String, usize> = pool.commits.iter().enumerate().map(|(index, commit)| (commit, index)).collect();
                    sampled.sort_by_key(|commit| order.get(commit).copied().unwrap_or(usize::MAX));
                }
                let sample = Sample {
                    commits: sampled,
                    touching: count,
                    outside,
                };
                (id.clone(), sample)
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

    /// How many changes `id` samples, given the sweep's `changes`: those outside its relevance hints too.
    pub fn sampled(&self, id: &str, changes: &[Change]) -> usize {
        self.samples.get(id).map_or(changes.len(), |sample| sample.commits.len())
    }

    /// Whether `id` sampled the change into `after` though it touches none of its relevance hints.
    pub fn outside_hints(&self, id: &str, after: &str) -> bool {
        self.samples
            .get(id)
            .and_then(|sample| sample.outside.as_ref())
            .is_some_and(|outside| outside.iter().any(|commit| commit == after))
    }

    /// `cell` marked `outsideHints` when its projection sampled its change though it touches none of its relevance
    /// hints; unmarked otherwise, whatever an earlier sweep's kept cell said.
    pub fn mark(&self, mut cell: Value) -> Value {
        let outside = self.outside_hints(
            cell["projection"].as_str().unwrap_or_default(),
            cell["after"].as_str().unwrap_or_default(),
        );
        if let Some(object) = cell.as_object_mut() {
            if outside {
                object.insert("outsideHints".to_owned(), json!(true));
            } else {
                object.remove("outsideHints");
            }
        }
        cell
    }

    pub fn touch(&self, id: &str) -> Option<Touch> {
        self.samples.get(id).map(|sample| Touch {
            touching: sample.touching,
            window: self.window,
        })
    }

    /// `row` with how many changes its projection `sampled` of those `touching` its files, when it has a sample; and,
    /// sampled by its relevance hints, how many it sampled that touch none of them (`outsideHints`).
    pub fn annotate(&self, mut row: Value) -> Value {
        if let Some(sample) = row["projection"].as_str().and_then(|id| self.samples.get(id)) {
            row["sampled"] = json!(sample.sampled());
            row["touching"] = json!(sample.touching);
            if let Some(outside) = &sample.outside {
                row["outsideHints"] = json!(outside.len());
            }
        }
        row
    }
}

impl Sampling {
    /// The changes `id` sampled from the changes `pool` describes ([`describe`]), in words: the pool itself, `the 20
    /// changes sampled from` it, or `the 5 changes sampled from the 49 of` it `that touched its files`, and `and 2 of
    /// the rest` for those it sampled outside its relevance hints.
    pub fn span(&self, id: &str, pool: &str) -> String {
        let plural = |count: usize| if count == 1 { "change" } else { "changes" };
        let Some(sample) = self.samples.get(id) else {
            return pool.to_owned();
        };
        let sampled = sample.sampled();
        if let Some(outside) = sample.outside.as_ref().filter(|outside| !outside.is_empty()) {
            return format!(
                "the {sampled} {} sampled from the {} of {pool} that touched its files, and {} of the rest",
                plural(sampled),
                sample.touching,
                outside.len()
            );
        }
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

/// `sampled N of M touching`, said of a row that has a sample, and `, 2 outside its relevance hints` of one sampled
/// by them.
pub fn sampled_text(row: &Value) -> Option<String> {
    let outside = row["outsideHints"]
        .as_u64()
        .filter(|outside| *outside > 0)
        .map(|outside| format!(", {outside} outside its relevance hints"))
        .unwrap_or_default();
    Some(format!(
        "sampled {} of {} touching{outside}",
        row["sampled"].as_u64()?,
        row["touching"].as_u64()?
    ))
}

/// Every change of `pool` some projection samples, newest first, read in full.
pub fn changes(runner: &Runner, root: &Path, pool: &Pool, sampling: &Sampling) -> Result<Vec<Change>> {
    window::read(runner, root, &sampling.commits(pool))
}
