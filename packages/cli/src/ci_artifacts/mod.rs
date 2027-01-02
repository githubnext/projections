//! CI artifacts as an extraction source: a commit CI already extracted with
//! the same definition is reused, verified, instead of extracted again.
//!
//! Artifacts come from directories the user names (`--artifact DIR`) and,
//! when downloading is enabled (`--remote`), from the repository's own completed
//! GitHub Actions runs for the commit, whatever their conclusion (for GitHub's
//! merge commit of a pull request, its pull request's runs), fetched with `gh`
//! into the per-user cache
//! (`artifacts/<repository>/<run>`). Every reused extraction is verified: its
//! file's SHA-256 against the manifest, its own digest, a clean commit equal to
//! the one asked for, the projection, and the definition digest.
//!
//! When CI has no extraction of a projection at a commit, [`Lookup::Missing`]
//! says why (a run still in progress, one that finished without publishing it,
//! a projection the run didn't produce, another definition, or no run at all,
//! as when a `paths` filter skipped it), so a consumer joining
//! saved extractions can tell data that isn't produced yet from data that
//! never will be.
//!
//! Only an authenticated extraction is `official`: one downloaded from a run
//! GitHub's API identifies as the repository's own CI output ([`github`]), or
//! an imported one whose artifact attestation verifies and names such a run.
//! Any other imported extraction is reused but labelled imported
//! (`official: false`), because nothing confirms the run its manifest names.

mod comparators;
mod constants;
mod contract;
pub(crate) mod github;
mod index;
mod renderers;

use crate::notice::Notice;
use crate::{artifact, runtime::Runner};
use anyhow::{Context, Result, ensure};
use contract::CONTRACT;
use index::{Index, extractions};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
};

/// The largest page GitHub takes as a pull request artifact (an `embedded_html` artifact's body), in bytes, as the
/// artifact contract the Action also reads states it.
pub fn max_pr_artifact_bytes() -> usize {
    CONTRACT.pull_request_artifact.max_bytes
}

/// The resolved repository path and original file bytes for the Action's batch.
pub(crate) fn batch_comparator(path: &str, bytes: &[u8]) -> Result<Value> {
    ensure!(
        path.chars().count() <= CONTRACT.comparator.max_path_length,
        "Comparator path is too long: {path}"
    );
    ensure!(bytes.len() <= CONTRACT.comparator.max_bytes, "Comparator file {path} exceeds 1 MiB");
    let mut copy = json!({"path":path, "rules":artifact::base64(bytes)});
    if !crate::project::prefix().is_empty() {
        copy["project"] = json!(crate::project::prefix());
    }
    Ok(copy)
}

#[derive(Clone)]
pub struct ComparatorCopy {
    pub(crate) project: String,
    pub(crate) path: String,
    pub(crate) bytes: Arc<[u8]>,
}

/// The run an artifact came from, and how that was established:
/// `authentication` is `download` or `attestation`, or `None` for an
/// unauthenticated import whose manifest alone names the run.
#[derive(Clone)]
pub(crate) struct Origin {
    repository: String,
    run: u64,
    workflow: Option<String>,
    authentication: Option<&'static str>,
    /// When it was downloaded with `gh`, and whether this run downloaded it: none for an imported directory.
    fetched: Option<Fetched>,
}

/// When a CI artifact was downloaded ([`DOWNLOADED_AT`]), and whether this run downloaded it or found it downloaded
/// before: what `provenance.execution.fetched` records, so hosts can say "downloaded just now" or "downloaded 18 Dec".
#[derive(Clone)]
pub(crate) struct Fetched {
    at: String,
    now: bool,
}

/// The field of a download's record that says when it was downloaded.
const DOWNLOADED_AT: &str = "downloadedAt";

/// What CI's artifacts hold for one projection at one commit.
pub enum Lookup {
    /// Its verified extraction, labelled with the run that produced it.
    Found(Value, Option<ComparatorCopy>),
    /// None, and, when an artifact source is configured, why: said as a
    /// sentence such as ``CI hasn't projected `files` at `abc1234`: run 7 is
    /// in_progress``.
    Missing(Option<Unprojected>),
}

/// Why CI's artifacts hold no extraction of a projection at a commit.
#[derive(Clone, Debug)]
pub struct Unprojected {
    projection: String,
    /// The commit, shortened as messages name it.
    commit: String,
    /// Why, as what CI recorded, GitHub's API answered or the CLI looked in says it.
    reason: String,
}

impl std::fmt::Display for Unprojected {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "CI hasn't projected {} at {}: {}",
            crate::runtime::code(&self.projection),
            crate::runtime::code(&self.commit),
            self.reason
        )
    }
}

impl Unprojected {
    /// The notice that it was extracted here instead.
    fn extracted_here(&self) -> Notice {
        crate::notice::extracted_here(&self.projection, &self.commit, &self.reason)
    }
}

/// The CI artifacts a runner may reuse.
#[derive(Default)]
pub struct Artifacts {
    directories: Vec<PathBuf>,
    download: bool,
    /// The workflow files whose runs' artifacts count (`ciWorkflows`); empty
    /// accepts those that use the Projections Action on the default branch.
    workflows: Vec<String>,
    index: Mutex<Option<Index>>,
    attempted: Mutex<BTreeSet<String>>,
    /// Why no run for a commit has its artifact, as GitHub's API answered when it was looked up.
    absent: Mutex<BTreeMap<String, String>>,
    /// What a command says about sides CI hasn't projected, drained by [`Artifacts::take_notices`].
    notices: Mutex<Vec<Notice>>,
}

impl Artifacts {
    /// Without Git only a full object name identifies an artifact's revision.
    pub(crate) fn names_commits(&self, before: &str, after: &str) -> bool {
        self.enabled()
            && [before, after]
                .iter()
                .all(|name| [40, 64].contains(&name.len()) && name.bytes().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()))
    }

    /// Artifacts in `directories`, and, when `download`, the repository's own
    /// CI runs' artifacts, from the workflow files `workflows` names.
    pub fn new(directories: Vec<PathBuf>, download: bool, workflows: Vec<String>) -> Self {
        Self {
            directories,
            download,
            workflows,
            ..Self::default()
        }
    }

    /// Whether any artifact source is configured.
    pub fn enabled(&self) -> bool {
        self.download || !self.directories.is_empty()
    }

    /// Records that a side CI hasn't projected (`reason`, from
    /// [`Lookup::Missing`]) was extracted here instead, for the command to say.
    pub fn extracted_instead(&self, reason: &Unprojected) {
        let notice = reason.extracted_here();
        let mut notices = self.notices.lock().expect("notices");
        if !notices.contains(&notice) {
            notices.push(notice);
        }
    }

    /// What the command should say about the sides CI hasn't projected, since this was last called.
    pub fn take_notices(&self) -> Vec<Notice> {
        std::mem::take(&mut *self.notices.lock().expect("notices"))
    }

    /// The verified extraction of projection `id` at `commit` with the
    /// definition digest `digest`, with `provenance.execution` naming its CI
    /// run and saying whether it is official (authenticated); else why there
    /// is none.
    pub fn find(&self, runner: &Runner, commit: &str, id: &str, digest: &str) -> Result<Lookup> {
        self.lookup(runner, commit, id, Some(digest))
    }

    fn for_commit(&self, runner: &Runner, commit: &str, matches: impl Fn(&index::Held) -> bool) -> Result<MutexGuard<'_, Option<Index>>> {
        let mut index = self.index.lock().expect("artifact index");
        if index.is_none() {
            *index = Some(self.load_all(runner)?);
        }
        let mut matching = index
            .as_ref()
            .expect("index")
            .held
            .iter()
            .filter(|held| held.commit == commit && matches(held));
        let found = matching.clone().next().is_some();
        if !matching.any(|held| held.origin.authentication.is_some())
            && self.download
            && self.attempted.lock().expect("attempts").insert(commit.to_owned())
        {
            let downloaded = match origin(runner) {
                // Without a GitHub origin there is no CI to look in, which is no failure: `--remote` also covers what
                // isn't CI's, such as a commit's installs, so the commit is extracted here, saying why.
                Err(error) => {
                    let reason = format!("{error:#}").replacen("This checkout", "this checkout", 1);
                    self.absent.lock().expect("absent").insert(commit.to_owned(), reason);
                    Ok(Index::default())
                }
                Ok(_) => github::GitHub::new(
                    runner,
                    &self.workflows,
                    &format!("looking up CI's extraction of {}", crate::runtime::short(commit)),
                )
                .and_then(|github| match github.download(commit, &downloads(runner)?)? {
                    github::Download::Found(directory, now) => load(
                        &directory,
                        recorded(&directory, &self.workflows, Some(github.origin())).map(|mut origin| {
                            if let Some(fetched) = &mut origin.fetched {
                                fetched.now = now;
                            }
                            origin
                        }),
                    ),
                    github::Download::Absent(reason) => {
                        self.absent.lock().expect("absent").insert(commit.to_owned(), reason);
                        Ok(Index::default())
                    }
                }),
            };
            match downloaded {
                Ok(loaded) => index.as_mut().expect("index").extend(loaded),
                // Downloading only tried to authenticate a usable import.
                Err(error) if found => {
                    eprintln!(
                        "projections: note: CI's artifact for {commit} couldn't be downloaded, so the imported one is used ({error:#})"
                    );
                }
                Err(error) => {
                    // Not attempted after all: a later read of the commit fails the same way, never extracting locally
                    // as if CI had published nothing.
                    self.attempted.lock().expect("attempts").remove(commit);
                    return Err(error);
                }
            }
        }
        Ok(index)
    }

    pub(crate) fn ids(&self, runner: &Runner, commit: &str) -> Result<BTreeSet<String>> {
        let index = self.for_commit(runner, commit, |_| true)?;
        let index = index.as_ref().expect("index");
        let mut ids: BTreeSet<_> = index
            .held
            .iter()
            .filter(|held| held.commit == commit)
            .map(|held| held.id.clone())
            .collect();
        if let Some(listed) = index.listed.get(commit) {
            ids.extend(listed.iter().cloned());
        } else {
            ensure!(!ids.is_empty(), "Missing CI artifact for {commit}");
        }
        Ok(ids)
    }

    pub(crate) fn lookup(&self, runner: &Runner, commit: &str, id: &str, digest: Option<&str>) -> Result<Lookup> {
        if !self.enabled() {
            return Ok(Lookup::Missing(None));
        }
        let matches = |held: &index::Held| held.id == id && digest.is_none_or(|digest| held.digest == digest);
        let index = self.for_commit(runner, commit, matches)?;
        let mut candidates = index
            .as_ref()
            .expect("index")
            .held
            .iter()
            .filter(|held| held.commit == commit && matches(held));
        let found = candidates
            .clone()
            .find(|held| held.origin.authentication.is_some())
            .or_else(|| candidates.next())
            .cloned();
        let Some(held) = found else {
            let reason = self.missing(index.as_ref().expect("index"), commit, id);
            return Ok(Lookup::Missing(Some(Unprojected {
                projection: id.to_owned(),
                commit: crate::runtime::short(commit),
                reason,
            })));
        };
        let mut document = held.document;
        let previous = document["provenance"]["execution"].clone();
        let origin = held.origin;
        let mut ci = json!({"repository": origin.repository, "run": origin.run});
        if let Some(workflow) = origin.workflow {
            ci["workflow"] = json!(workflow);
        }
        if let Some(authentication) = origin.authentication {
            ci["authentication"] = json!(authentication);
        }
        // The run the repository's CI published is the commit's official
        // extraction; an unauthenticated import is reused, labelled imported.
        let mut execution = json!({
            "source": "ci",
            "fidelity": previous["fidelity"].as_str().unwrap_or("exact"),
            "official": origin.authentication.is_some(),
            "ci": ci,
        });
        if let Some(fetched) = &origin.fetched {
            execution["fetched"] = json!({"at": fetched.at, "now": fetched.now});
        }
        for field in [
            "tree",
            "strategy",
            "prepared",
            "scope",
            "buildOutputs",
            "determinism",
            "environment",
            "at",
        ] {
            if let Some(value) = previous.get(field) {
                execution[field] = value.clone();
            }
        }
        document["provenance"]["execution"] = execution;
        Ok(Lookup::Found(artifact::validate_extraction(&document)?, held.comparator))
    }

    /// Why the artifacts hold no extraction of `id` at `commit` with the
    /// active definition: what a run recorded for it, another definition, or
    /// what GitHub's API said about the commit's runs.
    fn missing(&self, index: &Index, commit: &str, id: &str) -> String {
        if let Some(reason) = index.recorded(commit, id) {
            return reason;
        }
        if let Some(reason) = self.absent.lock().expect("absent").get(commit) {
            return reason.clone();
        }
        if self.download {
            "no artifact of the Projections workflow holds it".to_owned()
        } else {
            "no artifact passed with --artifact holds it, and without --remote none is downloaded".to_owned()
        }
    }

    /// The extractions of the named directories (authenticated by their
    /// attestations when downloading is enabled) and of earlier downloads.
    fn load_all(&self, runner: &Runner) -> Result<Index> {
        let github = (self.download && !self.directories.is_empty())
            .then(|| github::GitHub::new(runner, &self.workflows, "verifying the attestations of the --artifact directories"));
        let mut held = Index::default();
        for directory in &self.directories {
            let manifest_path = directory.join(&CONTRACT.manifest);
            let manifest = manifest(directory)?;
            let claimed = Origin {
                repository: format!(
                    "{}/{}",
                    manifest["repository"]["owner"].as_str().unwrap_or("unknown"),
                    manifest["repository"]["name"].as_str().unwrap_or("unknown")
                ),
                run: manifest["run"]["id"].as_u64().unwrap_or(0).max(1),
                workflow: None,
                authentication: None,
                fetched: None,
            };
            let origin = match &github {
                Some(Ok(github)) => github.attested(&manifest_path, &manifest).unwrap_or_else(|error| {
                    eprintln!(
                        "projections: note: {} is reused as imported, not official: its attestation isn't verified ({error:#})",
                        directory.display()
                    );
                    claimed
                }),
                _ => claimed,
            };
            held.extend(extractions(directory, &manifest, &origin)?);
        }
        // Earlier downloads count only for the current origin repository.
        let current = origin(runner).ok();
        for directory in cached(runner) {
            if let Some(origin) = recorded(
                &directory,
                &self.workflows,
                current.as_ref().map(|(host, repository)| (host.as_str(), repository.as_str())),
            ) {
                held.extend(load(&directory, Some(origin))?);
            }
        }
        Ok(held)
    }
}

/// Where the run a download came from is recorded: beside it, outside the
/// artifact's own files.
fn record_path(directory: &Path) -> PathBuf {
    directory.with_extension("json")
}

/// The run `directory` was downloaded from, as recorded when GitHub's API
/// identified it, if it was downloaded from `current` (the origin's host and
/// repository) and the active policy still accepts its workflow: one
/// `workflows` names, or, when it names none, one accepted because it used the
/// Projections Action (not merely because a configuration named it). A
/// download without a complete record (from an earlier version, which didn't
/// check the run) isn't used.
fn recorded(directory: &Path, workflows: &[String], current: Option<(&str, &str)>) -> Option<Origin> {
    let record: Value = serde_json::from_slice(&fs::read(record_path(directory)).ok()?).ok()?;
    let (host, repository) = current?;
    let same = |field: &str, value: &str| record[field].as_str().is_some_and(|recorded| recorded.eq_ignore_ascii_case(value));
    if !same("host", host) || !same("repository", repository) {
        return None;
    }
    let workflow = record["workflow"].as_str()?.to_owned();
    let basis = github::Basis::parse(record["basis"].as_str()?)?;
    let accepted = if workflows.is_empty() {
        basis == github::Basis::UsesAction
    } else {
        github::names(workflows, &workflow)
    };
    if !accepted {
        return None;
    }
    Some(Origin {
        repository: record["repository"].as_str()?.to_owned(),
        run: record["run"].as_u64().filter(|run| *run > 0)?,
        workflow: Some(workflow),
        authentication: Some("download"),
        fetched: record[DOWNLOADED_AT].as_str().map(|at| Fetched {
            at: at.to_owned(),
            now: false,
        }),
    })
}

/// Previously downloaded artifacts of this repository.
fn cached(runner: &Runner) -> Vec<PathBuf> {
    let Ok(directory) = downloads(runner) else {
        return Vec::new();
    };
    fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.join(&CONTRACT.manifest).is_file())
        .collect()
}

fn downloads(runner: &Runner) -> Result<PathBuf> {
    Ok(runner
        .cache_base()?
        .join("artifacts")
        .join(crate::extraction_cache::repository_name(&runner.common_directory()?)))
}

/// An artifact directory's manifest, of a version the artifact contract
/// says the CLI reads and within what it imports. A directory without one,
/// or with an invalid one, is an error naming it.
fn manifest(directory: &Path) -> Result<Value> {
    let manifest_path = directory.join(&CONTRACT.manifest);
    let limits = CONTRACT.import();
    let manifest = artifact::parse(std::str::from_utf8(&artifact::read_artifact(
        &manifest_path,
        limits.manifest_bytes,
    )?)?)
    .with_context(|| format!("Invalid CI artifact manifest {}", manifest_path.display()))?;
    ensure!(
        manifest["format"] == "projections.artifact" && CONTRACT.readable(&manifest["version"]).is_some(),
        "{} is not a projections.artifact manifest of a version this CLI reads",
        manifest_path.display()
    );
    let listed = manifest["projections"].as_array().map_or(0, Vec::len);
    ensure!(
        listed <= limits.projections,
        "{} lists {listed} projections, more than the {} the CLI imports",
        manifest_path.display(),
        limits.projections
    );
    Ok(manifest)
}

/// The extractions a downloaded artifact directory holds, from the run
/// `origin` names; none without one.
fn load(directory: &Path, origin: Option<Origin>) -> Result<Index> {
    let Some(origin) = origin else {
        return Ok(Index::default());
    };
    extractions(directory, &manifest(directory)?, &origin)
}

/// The GitHub host and `OWNER/REPO` of this checkout's `origin` remote.
pub fn origin(runner: &Runner) -> Result<(String, String)> {
    let root = runner.repository_root()?;
    let remote = runner
        .git_text(&root, &["remote", "get-url", "origin"])
        .context("This checkout has no origin remote, so its CI artifacts can't be found")?;
    let remote = remote.trim_end_matches(".git");
    let path = remote
        .strip_prefix("git@")
        .map(|rest| rest.replacen(':', "/", 1))
        .or_else(|| {
            remote
                .split_once("://")
                .map(|(_, rest)| rest.rsplit_once('@').map_or(rest, |(_, rest)| rest).to_owned())
        })
        .with_context(|| format!("Can't read a GitHub repository from the origin remote {remote}"))?;
    let parts: Vec<&str> = path.split('/').collect();
    let [host, owner, name] = parts[..] else {
        anyhow::bail!("Can't read a GitHub repository from the origin remote {remote}");
    };
    Ok((host.to_owned(), format!("{owner}/{name}")))
}
