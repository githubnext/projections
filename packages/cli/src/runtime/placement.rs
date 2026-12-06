//! Where an extraction runs: in place, in a workspace, from Git objects or
//! materialized, and whether what it read stayed the same.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::{
    Runner, effective_scope,
    revision::{Revision, Storage, named_paths, unwritable_limitation},
    short,
};

/// What an in-place extraction checks afterwards, to tell whether what it read
/// changed while it ran.
pub(super) enum Check {
    /// The working tree, with its tree hash before the run.
    WorkingTree(String),
    /// The checkout's `HEAD`, clean (or, `untracked`, with unmodified tracked files).
    Head { untracked: bool },
}

/// Where and how one extractor runs, and what its provenance records.
pub(super) struct Placement {
    /// `in-place`, `workspace`, `materialized` or `git-objects`.
    pub(super) mode: &'static str,
    /// The directory examined, when the revision is on disk.
    pub(super) root: Option<PathBuf>,
    /// The definition revision's directory. The extractor's working directory
    /// is the definition's project in it.
    pub(super) cwd: PathBuf,
    /// Where the project's dependencies are installed for this run.
    pub(super) checkout: Option<PathBuf>,
    /// The Git directory and tree, in `git-objects` mode.
    pub(super) git: Option<(PathBuf, String)>,
    /// The provenance source.
    pub(super) source: &'static str,
    /// The workspace strategy, when the revision was put in one.
    pub(super) strategy: Option<&'static str>,
    /// `exact`, `approximate` or `stale`.
    pub(super) fidelity: &'static str,
    /// The examined Git tree.
    pub(super) tree: Option<String>,
    pub(super) limitations: Vec<String>,
    pub(super) check: Option<Check>,
    /// The environment's prepare steps that applied: `{id, key}`.
    pub(super) prepared: Vec<Value>,
    /// The build outputs the extractor is given: `{path, sha256}`.
    pub(super) build_outputs: Vec<Value>,
    /// The examined revision's own files, listed before any prepare step ran:
    /// the file `repository.files` names. `None` in `git-objects` mode, where
    /// the tree is the list.
    pub(super) files: Option<tempfile::NamedTempFile>,
    /// Whether installing the commit's Node packages failed, so its
    /// dependencies were borrowed instead: not cached, so a later run installs again.
    pub(super) install_failed: bool,
    /// The workspace, locked until the run is recorded.
    pub(super) _lease: Option<crate::workspaces::Lease>,
    /// Temporary directories kept until the run is recorded.
    pub(super) _scratch: Vec<TempDir>,
    /// Materializations kept until the run is recorded.
    pub(super) _held: Vec<Revision>,
}

impl Placement {
    /// Names, in the request's `repository`, the revision's own files
    /// (`files`) and the build outputs the extractor is given (`buildOutputs`).
    pub(super) fn describe_files(&self, repository: &mut Value) {
        if !self.build_outputs.is_empty() {
            repository["buildOutputs"] = self.build_outputs.iter().map(|file| file["path"].clone()).collect();
        }
        if let Some(files) = &self.files {
            repository["files"] = json!({"file": files.path()});
        }
    }
}

impl Runner {
    /// Where an extractor examines `examined`, with `program`'s definition:
    ///
    /// - under container isolation, temporary materializations of both;
    /// - for a built-in that only reads files, the working tree in place or a
    ///   commit's Git objects, with nothing on disk (but in place when the commit
    ///   can be and the definition declares build outputs, which aren't in Git);
    /// - otherwise in place when the examined revision is the working tree, or a
    ///   commit that is the clean checkout's `HEAD` (or, with `--in-place`, one
    ///   whose tracked files are unmodified);
    /// - otherwise a workspace holding the commit.
    pub(super) fn place(&self, examined: &Revision, program: &Revision, definition: &Value, files_only: bool) -> Result<Placement> {
        let repository = self.repository_root()?;
        let mut notes = Vec::new();
        if self.isolation.is_some() {
            let holds_program = examined.repository == program.repository;
            let copy = self.materialize_noting(
                examined,
                scoped_paths(definition).as_deref(),
                holds_program.then_some(definition),
                &mut notes,
            )?;
            let definition = (!holds_program)
                .then(|| self.materialize_noting(program, Some(&program_paths(definition)), Some(definition), &mut notes))
                .transpose()?;
            let root = copy.root().to_path_buf();
            let cwd = definition
                .as_ref()
                .map_or_else(|| root.clone(), |revision| revision.root().to_path_buf());
            let files = Some(files_list(&copy.files)?);
            return Ok(Placement {
                mode: "materialized",
                root: Some(root),
                cwd,
                checkout: None,
                git: None,
                source: "local-materialized",
                strategy: None,
                fidelity: "exact",
                tree: examined.tree.clone(),
                limitations: [examined.materialized_limitation().to_owned()].into_iter().chain(notes).collect(),
                check: None,
                prepared: Vec::new(),
                build_outputs: Vec::new(),
                files,
                install_failed: false,
                _lease: None,
                _scratch: Vec::new(),
                _held: [Some(copy), definition].into_iter().flatten().collect(),
            });
        }
        // Build outputs are on disk, so a commit that can be read in place is.
        let outputs_in_place = !super::build_outputs::declared(definition).is_empty() && self.in_place(examined)?.is_some();
        if files_only && examined.is_commit() && !outputs_in_place {
            let directory = self.git_text(&repository, &["rev-parse", "--git-common-dir"])?;
            let directory = repository.join(directory);
            return Ok(Placement {
                mode: "git-objects",
                root: None,
                cwd: repository,
                checkout: None,
                git: Some((
                    projections_extractor_sdk::canonical(&directory)?,
                    examined.tree.clone().context("Missing commit tree")?,
                )),
                source: "local-git-objects",
                strategy: None,
                fidelity: "exact",
                tree: examined.tree.clone(),
                limitations: vec!["Read from immutable Git objects without checkout filters; nothing was materialized.".into()],
                check: None,
                prepared: Vec::new(),
                build_outputs: Vec::new(),
                files: None,
                install_failed: false,
                _lease: None,
                _scratch: Vec::new(),
                _held: Vec::new(),
            });
        }
        let program_directory = |held: &mut Vec<Revision>, notes: &mut Vec<String>| -> Result<PathBuf> {
            if program.repository == examined.repository {
                return Ok(PathBuf::new());
            }
            if self.in_place(program)?.is_some() {
                return Ok(repository.clone());
            }
            let copy = self.materialize_noting(program, Some(&program_paths(definition)), Some(definition), notes)?;
            let root = copy.root().to_path_buf();
            held.push(copy);
            Ok(root)
        };
        let mut held = Vec::new();
        if let Some(check) = self.in_place(examined)? {
            let mut cwd = program_directory(&mut held, &mut notes)?;
            if cwd.as_os_str().is_empty() {
                cwd = repository.clone();
            }
            let tree = match &check {
                Check::WorkingTree(tree) => Some(tree.clone()),
                Check::Head { .. } => examined.tree.clone(),
            };
            let limitation = match &check {
                Check::WorkingTree(_) => {
                    "Extracted in place in the working tree: its files are what Git lists (tracked, and untracked files it doesn't ignore), and tools may also read ignored files such as installed dependencies. The working tree's identity was checked before and after."
                }
                Check::Head { untracked: false } => {
                    "Extracted in place in a clean checkout of this commit; tools may also read ignored files such as installed dependencies."
                }
                Check::Head { untracked: true } => {
                    "Extracted in place (--in-place) in a checkout of this commit whose tracked files are unmodified; untracked and ignored files, such as build output, were present."
                }
            };
            let files = Some(files_list(&on_disk(&repository, examined))?);
            return Ok(Placement {
                mode: "in-place",
                root: Some(repository.clone()),
                cwd,
                checkout: Some(repository),
                git: None,
                source: "local-in-place",
                strategy: None,
                fidelity: "exact",
                tree,
                limitations: [limitation.to_owned()].into_iter().chain(notes).collect(),
                check: Some(check),
                prepared: Vec::new(),
                build_outputs: Vec::new(),
                files,
                install_failed: false,
                _lease: None,
                _scratch: Vec::new(),
                _held: held,
            });
        }
        // A toolchain on a commit that isn't checked out: the only case that
        // needs files on disk, in a workspace the strategy chooses. The
        // environment is part of the definition, so read it from `program`.
        let environment = self.environment_of(program)?;
        let choice = crate::workspaces::choose(
            self,
            self.workspace,
            environment.as_ref().and_then(|environment| environment.strategy.as_deref()),
        )?;
        let commit = examined.repository["commit"].as_str().unwrap_or_default();
        let scope = effective_scope(definition);
        let mut limitations = Vec::new();
        let mut scratches = Vec::new();
        let (mode, source, strategy, root, records, lease, files) = match choice.strategy {
            crate::workspaces::Strategy::None => bail!(
                "This toolchain extractor needs commit {} checked out, and the workspace strategy is none ({}). Extract it in place (check it out), reuse CI's extraction (--ci or --artifact DIR), or choose a strategy with --workspace worktree",
                short(commit),
                choice.reason
            ),
            crate::workspaces::Strategy::Fresh => {
                let holds_program = (examined.repository == program.repository).then_some(definition);
                let copy = self.materialize_noting(examined, scoped_paths(definition).as_deref(), holds_program, &mut notes)?;
                let root = copy.root().to_path_buf();
                let files = copy.files.clone();
                held.push(copy);
                limitations.push(examined.materialized_limitation().to_owned());
                // A fresh copy's prepare runs are recorded beside it, so they always run.
                let scratch = tempfile::Builder::new().prefix("projections-records-").tempdir()?;
                // Its logs outlive it, so a failure's log can still be read: in the per-user cache, when there is one.
                let records = match self.fresh_logs(commit) {
                    Ok(logs) => crate::environment::Records::with_logs(scratch.path().to_path_buf(), logs),
                    Err(_) => crate::environment::Records::new(scratch.path().to_path_buf()),
                };
                scratches.push(scratch);
                ("materialized", "local-materialized", "fresh", root, records, None, files)
            }
            strategy => {
                let lease = crate::workspaces::lease(self, commit, strategy, scope.as_deref())?;
                limitations.extend(lease.notes.iter().cloned());
                limitations.push(format!(
                    "Extracted in a {} workspace Projections owns, checked out at this commit; ignored files from earlier uses (prepared dependencies, build caches) remain.",
                    lease.strategy.as_str()
                ));
                let files = on_disk(&lease.root, examined);
                (
                    "workspace",
                    "local-workspace",
                    lease.strategy.as_str(),
                    lease.root.clone(),
                    lease.records.clone(),
                    Some(lease),
                    files,
                )
            }
        };
        // The revision's own files, listed before any prepare step writes
        // dependencies or generated files beside them.
        let files = Some(files_list(&files)?);
        // Its dependencies: prepared there by the environment's steps, or
        // borrowed from the user's checkout.
        let mut fidelity = "exact";
        let mut prepared = Vec::new();
        let mut install_failed = false;
        let checkout = match &environment {
            Some(environment) if !environment.prepare.is_empty() && self.trust => {
                let keys = self.prepare_keys(examined, environment)?;
                let outcomes = crate::environment::prepare(
                    self,
                    &root,
                    environment,
                    &keys,
                    &records,
                    &crate::environment::Options::default(),
                    &|event| self.progress(event),
                )?;
                prepared = outcomes
                    .iter()
                    .map(|outcome| json!({"id": outcome["id"], "key": outcome["key"]}))
                    .collect();
                root.clone()
            }
            _ => {
                let differing = self.borrowed_lockfiles(examined)?;
                let install = self.node_install(examined, definition, &differing);
                let mut checkout = repository.clone();
                let mut failure = None;
                if let Some(install) = install.as_ref().filter(|_| self.trust) {
                    let path = self.environment(&[])?.get("PATH").map(std::ffi::OsString::from);
                    let keys = self.prepare_keys(examined, &install.environment)?;
                    if let Some(unavailable) = install.unavailable(path.as_deref(), &keys, &records) {
                        // Nothing to run: say which tool is missing, once, rather than fail the same way each time.
                        self.install_failed(super::InstallFailure {
                            commit: commit.to_owned(),
                            unavailable: Some(unavailable.clone()),
                            failure: unavailable.clone(),
                            said: Vec::new(),
                            log: None,
                        });
                        failure = Some(unavailable);
                    } else {
                        match crate::environment::prepare(
                            self,
                            &root,
                            &install.environment,
                            &keys,
                            &records,
                            &crate::environment::Options::default(),
                            &|event| self.progress(event),
                        ) {
                            Ok(outcomes) => {
                                prepared = outcomes
                                    .iter()
                                    .map(|outcome| json!({"id": outcome["id"], "key": outcome["key"]}))
                                    .collect();
                                limitations.push(format!(
                                    "The workspace installed this commit's own Node packages with scripts disabled ({}), because its lockfiles differ from the working tree's ({}).",
                                    install.commands(),
                                    named_paths(&install.differing)
                                ));
                                checkout = root.clone();
                            }
                            Err(error) => {
                                self.check_cancelled()?;
                                let (reported, reason) = super::InstallFailure::of(commit, &error);
                                self.install_failed(reported);
                                failure = Some(reason);
                            }
                        }
                    }
                }
                if checkout == repository {
                    if let Some(reason) = failure {
                        fidelity = "approximate";
                        install_failed = true;
                        limitations.push(format!(
                            "Approximate: this commit's lockfiles differ from the working tree's ({}), and installing its own Node packages failed: {reason}. Dependencies were borrowed from the working tree instead.",
                            named_paths(&differing)
                        ));
                    } else if !differing.is_empty() {
                        fidelity = "approximate";
                        let remedy = if install.is_some() {
                            "Pass --trust to install this commit's own Node packages with scripts disabled, or declare prepare steps in"
                        } else {
                            "Declare prepare steps in"
                        };
                        limitations.push(format!(
                            "Approximate: dependencies were borrowed from the working tree, whose lockfiles differ from this commit's ({}). {remedy} {} so a workspace installs this commit's own.",
                            named_paths(&differing),
                            ".github/projections/environment.json"
                        ));
                    } else {
                        limitations.push("Dependencies were borrowed from the working tree, whose lockfiles match this commit's.".into());
                    }
                }
                checkout
            }
        };
        let mut cwd = program_directory(&mut held, &mut notes)?;
        if cwd.as_os_str().is_empty() {
            cwd = root.clone();
        }
        limitations.extend(notes);
        Ok(Placement {
            mode,
            root: Some(root),
            cwd,
            checkout: Some(checkout),
            git: None,
            source,
            strategy: Some(strategy),
            fidelity,
            tree: examined.tree.clone(),
            limitations,
            check: None,
            prepared,
            build_outputs: Vec::new(),
            files,
            install_failed,
            _lease: lease,
            _scratch: scratches,
            _held: held,
        })
    }

    /// [`Runner::materialize_within`], recording its note. When the copy holds
    /// `program`'s own files, each one it runs or declares must have been written.
    fn materialize_noting(
        &self,
        revision: &Revision,
        paths: Option<&[String]>,
        program: Option<&Value>,
        notes: &mut Vec<String>,
    ) -> Result<Revision> {
        let (copy, note) = self.materialize_within(revision, paths)?;
        notes.extend(note);
        for path in program.map(required_paths).unwrap_or_default() {
            copy.require_writable(&path, "Extractor file")?;
        }
        // Paths found to collide only once written out (on a case-insensitive file system).
        let collided: Vec<String> = copy
            .unwritable
            .iter()
            .filter(|(path, _)| !revision.unwritable.contains_key(*path))
            .map(|(path, reason)| format!("{path} ({reason})"))
            .collect();
        if !collided.is_empty() {
            notes.push(unwritable_limitation(&collided));
        }
        Ok(copy)
    }

    /// How `revision` can be read in place, if it can: the working tree (with
    /// its identity now), or a commit that is the checkout's `HEAD` with a clean
    /// working tree (or, with `--in-place`, unmodified tracked files).
    pub(super) fn in_place(&self, revision: &Revision) -> Result<Option<Check>> {
        match &revision.storage {
            Storage::InPlace(_) => Ok(Some(Check::WorkingTree(self.identity(revision)?))),
            Storage::Temporary(_) => Ok(None),
            Storage::Objects => {
                let root = self.repository_root()?;
                if self.git_text(&root, &["rev-parse", "--is-bare-repository"])? == "true" {
                    return Ok(None);
                }
                let commit = revision.repository["commit"].as_str().unwrap_or_default();
                if self.resolve(&root, "HEAD")? != commit {
                    return Ok(None);
                }
                let check = Check::Head {
                    untracked: self.in_place_allowed,
                };
                Ok(self.head_clean(&root, self.in_place_allowed)?.then_some(check))
            }
        }
    }

    /// Whether the checkout's tracked files (and, unless `untracked`, its
    /// untracked files too) match `HEAD`.
    fn head_clean(&self, root: &Path, untracked: bool) -> Result<bool> {
        let status = self.git(
            root,
            &[
                "status",
                "--porcelain=v1",
                "-z",
                if untracked {
                    "--untracked-files=no"
                } else {
                    "--untracked-files=all"
                },
            ],
            None,
            16 * 1024 * 1024,
        )?;
        Ok(status.is_empty())
    }

    /// Whether what an in-place run read is still what it was before.
    pub(super) fn unchanged(&self, check: &Check) -> Result<bool> {
        match check {
            Check::WorkingTree(tree) => Ok(&self.working_tree()? == tree),
            Check::Head { untracked } => {
                let root = self.repository_root()?;
                let commit = self.resolve(&root, "HEAD")?;
                let current = self.current.lock().expect("revision lock")["commit"].clone();
                Ok(current == commit && self.head_clean(&root, *untracked)?)
            }
        }
    }
}

/// A read-only file listing `files`, repository-relative, as a JSON array in
/// byte order: what `repository.files` names.
pub(super) fn files_list(files: &[String]) -> Result<tempfile::NamedTempFile> {
    let mut sorted: Vec<&str> = files.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    sorted.dedup();
    let mut file = tempfile::Builder::new().prefix("projections-files-").suffix(".json").tempfile()?;
    let mut writer = std::io::BufWriter::new(file.as_file_mut());
    serde_json::to_writer(&mut writer, &sorted)?;
    std::io::Write::flush(&mut writer)?;
    drop(writer);
    file.as_file().sync_all()?;
    Ok(file)
}

/// `revision`'s files present under `root`, a checkout of it: files a sparse
/// or partial checkout left out (in the working tree, skip-worktree entries,
/// which Git doesn't report as deleted) aren't there to read.
pub(super) fn on_disk(root: &Path, revision: &Revision) -> Vec<String> {
    revision
        .files
        .iter()
        .filter(|file| std::fs::symlink_metadata(root.join(file)).is_ok_and(|stat| stat.is_file() || stat.file_type().is_symlink()))
        .cloned()
        .collect()
}

/// What running a definition's extractor needs of the revision that defines
/// it: the definition directories, its declared sources, and the command's
/// arguments that are paths (relative to its project), repository-relative.
pub(super) fn program_paths(definition: &Value) -> Vec<String> {
    let mut paths: Vec<String> = super::definition_directories().into();
    paths.extend(crate::artifact::definition_sources(definition));
    for argument in definition["extractor"]["command"].as_array().into_iter().flatten().skip(1) {
        let argument = argument.as_str().unwrap_or_default();
        if argument.contains('/')
            && !argument.starts_with(['/', '-'])
            && let Ok(path) = crate::project::resolve(argument)
            && !path.is_empty()
        {
            paths.push(path);
        }
    }
    paths.sort();
    paths.dedup();
    paths
}

/// The files a definition's extractor runs or declares: its declared sources
/// and the command's program and arguments that are relative paths,
/// repository-relative. A skipped one fails the extraction instead of running
/// whatever else holds its name.
fn required_paths(definition: &Value) -> Vec<String> {
    let mut paths = crate::artifact::definition_sources(definition);
    for argument in definition["extractor"]["command"].as_array().into_iter().flatten() {
        let argument = argument.as_str().unwrap_or_default();
        if argument.contains('/')
            && !argument.starts_with(['/', '-'])
            && let Ok(path) = crate::project::resolve(argument)
            && !path.is_empty()
        {
            paths.push(path);
        }
    }
    paths
}

/// The examined revision's paths a scoped definition needs: its scope and its own files.
fn scoped_paths(definition: &Value) -> Option<Vec<String>> {
    let mut paths = effective_scope(definition)?;
    paths.extend(program_paths(definition));
    paths.sort();
    paths.dedup();
    Some(paths)
}

/// How long a fresh copy's prepare logs are kept.
const FRESH_LOGS_KEPT: std::time::Duration = std::time::Duration::from_secs(7 * 24 * 60 * 60);

impl Runner {
    /// A new directory for the prepare logs of a fresh copy of `commit`, under the per-user cache: the copy and its
    /// records are removed after the run, but a failure names its log, which must still be there to read. Logs older
    /// than a week are removed as new ones are made.
    fn fresh_logs(&self, commit: &str) -> Result<PathBuf> {
        let base = self
            .cache_base()?
            .join("logs")
            .join(crate::extraction_cache::repository_name(&self.common_directory()?));
        crate::cache::private_directory(&base)?;
        if let Ok(entries) = std::fs::read_dir(&base) {
            for entry in entries.flatten() {
                let old = entry
                    .metadata()
                    .and_then(|metadata| metadata.modified())
                    .ok()
                    .and_then(|modified| modified.elapsed().ok())
                    .is_some_and(|age| age > FRESH_LOGS_KEPT);
                if old {
                    let _ = std::fs::remove_dir_all(entry.path());
                }
            }
        }
        let directory = tempfile::Builder::new()
            .prefix(&format!("{}-", short(commit)))
            .tempdir_in(&base)?
            .keep();
        Ok(directory)
    }
}
