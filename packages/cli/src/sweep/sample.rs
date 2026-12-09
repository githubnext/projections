//! Each projection's own sample of a sweep's window. A projection whose files a change doesn't touch can't change on
//! it, so rather than every projection sweeping the same changes, each samples its changes from those of the window
//! that touch its files, read from Git (`git log --name-only`) without extracting anything, people's changes before
//! bots' ([`super::humans`]). Its signal then combines how often changes touch it (its touch rate) with how often its
//! sampled changes changed it.
//!
//! What a projection reads ([`footprint`]): the paths its definition's `execution.scope` names, which are all its
//! extractor is given; else its relevance hints, the globs its definition's `relevance` names or, without them, its
//! built-in extractor's default for its inputs. Hints are soft: they never limit what an extractor reads, so a
//! projection sampled by them also sweeps a few of the changes that touch none of them ([`outside`]), and a hint too
//! narrow shows when one of those changes it. A projection with neither (a custom extractor, or a built-in that may
//! read any file) may read anywhere, so every change touches it. A candidate's project (`basis.project`) only ranks it
//! for [`crate::explore::cap`] ([`touches`]): it isn't all an extractor may read.

use super::footprint::{Footprint, footprint};
use super::humans::humans_first;
use super::{Change, MAX_LAST, Window, log, window};
use crate::runtime::Runner;
use anyhow::Result;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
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
    /// Whether a bot made each change ([`super::bots`]), in `commits`' order, so samples take people's first
    /// ([`super::humans`]). Empty means none did.
    pub bots: Vec<bool>,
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
    let bots = log::bots(runner, root, &commits)?;
    Ok(Pool {
        commits,
        files,
        held,
        bots,
    })
}

/// `items` spread to `count` at most, like [`super::spread`] but past [`MAX_LAST`].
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
    /// The commits of the changes bots made.
    fn bot_commits(&self) -> HashSet<&String> {
        self.commits
            .iter()
            .zip(&self.bots)
            .filter_map(|(commit, bot)| bot.then_some(commit))
            .collect()
    }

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

/// Which changes of a pool touch a projection, and whether they were told by its relevance hints.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Touched {
    /// Whether each change of the pool touches it, in the pool's order.
    pub hits: Vec<bool>,
    /// Whether its relevance hints told them ([`Footprint::Hints`]), so its sample also takes a few changes that
    /// touch none of them ([`outside`]).
    pub hinted: bool,
    /// Whether each change of the pool could change it at all, in the pool's order: one that touches its scope, when
    /// it has one ([`Footprint::reachable`]). Its sample outside its hints is drawn only from these. Empty means all.
    pub reachable: Vec<bool>,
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
                hinted: matches!(footprint, Footprint::Hints(..)),
                reachable: pool.files.iter().map(|files| footprint.reachable(files)).collect(),
            };
            (id.clone(), touched)
        })
        .collect()
}

/// How many of the changes that touch none of a projection's relevance hints it samples, given that it samples
/// `sampled` of those that touch them: one for every ten, at least one. Few enough to cost little, enough that a hint
/// too narrow shows.
pub fn outside(sampled: usize) -> usize {
    sampled.div_ceil(10).max(1)
}

/// The most changes one projection samples: `--last` of those that touch it, and [`outside`] of those that touch
/// none of its relevance hints.
pub const MAX_SAMPLE: usize = MAX_LAST + MAX_LAST.div_ceil(10);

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
        self.commits.len().saturating_sub(self.outside.as_ref().map_or(0, Vec::len))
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
    /// Samples `last` of the changes of `pool` that touch each projection (`touched`, by ID), people's first and bots'
    /// in the slots left ([`humans_first`]), each spread across theirs; and, for one its relevance hints told,
    /// [`outside`] of those that touch none of them for as many as it sampled, chosen the same way.
    pub fn new(pool: &Pool, touched: &HashMap<String, Touched>, last: usize) -> Self {
        let bots = pool.bot_commits();
        let samples = touched
            .iter()
            .map(|(id, touched)| {
                let (mut touching, mut untouched) = (Vec::new(), Vec::new());
                for (index, (commit, hit)) in pool.commits.iter().zip(touched.hits.iter().copied()).enumerate() {
                    if hit {
                        touching.push(commit);
                    } else if touched.reachable.get(index).copied().unwrap_or(true) {
                        untouched.push(commit);
                    }
                }
                let count = touching.len();
                let commits = |changes: Vec<&String>, most: usize| -> Vec<String> {
                    if changes.is_empty() {
                        return Vec::new();
                    }
                    let changes = changes.into_iter().map(|commit| (commit.clone(), bots.contains(commit))).collect();
                    humans_first(changes, most)
                };
                let mut sampled = commits(touching, last);
                let outside = touched.hinted.then(|| commits(untouched, outside(sampled.len())));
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
    /// the rest` for those it sampled outside its relevance hints (`the 1 change of` it `sampled outside its relevance
    /// hints` when it sampled only those).
    pub fn span(&self, id: &str, pool: &str) -> String {
        let plural = |count: usize| if count == 1 { "change" } else { "changes" };
        let Some(sample) = self.samples.get(id) else {
            return pool.to_owned();
        };
        let sampled = sample.sampled();
        if let Some(outside) = sample.outside.as_ref().filter(|outside| !outside.is_empty() && sampled == 0) {
            return format!(
                "the {} {} of {pool} sampled outside its relevance hints",
                outside.len(),
                plural(outside.len())
            );
        }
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
