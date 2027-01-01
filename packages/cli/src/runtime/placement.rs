//! Where an extraction runs: in place, in a workspace, from Git objects or
//! materialized, and whether what it read stayed the same.

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::limitation::{self, InPlace, Limitation};

use super::{
    Runner,
    in_place::Check,
    lending::{self, Lent},
    listing,
    revision::{Revision, unwritable_limitation},
    short,
};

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
    pub(super) limitations: Vec<Limitation>,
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
    /// What the run borrowed, when the examined commit's own dependencies weren't installed: said with its failure, which
    /// a dependency newer or older than the commit's may explain ([`super::Circumstance`]).
    pub(super) borrowed: Option<String>,
    /// The environment's prepare steps that didn't run because they need `--trust`: what they prepare (a build, an
    /// install) is missing, so the run is approximate, isn't cached, and a failure says so.
    pub(super) unprepared: Option<String>,
    /// The working tree's installed packages lent to a copy or workspace whose dependencies are borrowed
    /// ([`super::lending`]), until the run is recorded: declared before what holds them, so they are removed first.
    pub(super) _lent: Vec<Lent>,
    /// The workspace, locked until the run is recorded.
    pub(super) _lease: Option<crate::workspaces::Lease>,
    /// Temporary directories kept until the run is recorded.
    pub(super) _scratch: Vec<TempDir>,
    /// Materializations kept until the run is recorded.
    pub(super) _held: Vec<Revision>,
    /// The definition's scope as the examined revision holds it, its globs resolved ([`Revision::scope`]): what the
    /// extractor's request names. `None` when it reads the whole revision.
    pub(super) scope: Option<Vec<String>>,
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
    ///   whose tracked files are unmodified) holding what a workspace would be
    ///   prepared with ([`Runner::in_place_for`]);
    /// - otherwise, for a custom extractor that only reads files (`access: files`), a temporary copy of the commit
    ///   with nothing prepared;
    /// - otherwise a workspace holding the commit.
    pub(super) fn place(&self, examined: &Revision, program: &Revision, definition: &Value, files_only: bool) -> Result<Placement> {
        let mut placement = self.place_anywhere(examined, program, definition, files_only)?;
        placement.scope = examined.scope_on(definition, placement.root.as_deref().or(examined.directory()));
        // Where the working tree's packages couldn't be lent, or load its source, the run says so.
        lending::say(&placement._lent, &mut placement.limitations);
        // An extractor reading a commit's Git objects reads its blobs itself: in a partial clone, those it reads are
        // fetched first, in one batch, rather than each as it reads it, within its time.
        if let Some((_, tree)) = &placement.git
            && self.clone_shape().partial.is_some()
        {
            let wanted = examined
                .entries
                .iter()
                .filter(|(path, _)| placement.scope.as_deref().is_none_or(|scope| super::scope::holds(scope, path)))
                .filter_map(|(_, (_, blob))| blob.as_deref())
                .collect();
            self.prefetch(tree, &wanted);
        }
        Ok(placement)
    }

    /// [`Runner::place`], before its scope is resolved.
    fn place_anywhere(&self, examined: &Revision, program: &Revision, definition: &Value, files_only: bool) -> Result<Placement> {
        let repository = self.repository_root()?;
        let mut notes = Vec::new();
        if self.isolation.is_some() {
            let holds_program = examined.repository == program.repository;
            let copy = self.materialize_noting(
                examined,
                scoped_paths(examined, definition).as_deref(),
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
            let files = Some(listing::files_list(&copy.files)?);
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
                limitations: [examined.materialized_limitation()].into_iter().chain(notes).collect(),
                check: None,
                prepared: Vec::new(),
                build_outputs: Vec::new(),
                files,
                install_failed: false,
                borrowed: None,
                unprepared: None,
                _lent: Vec::new(),
                _lease: None,
                _scratch: Vec::new(),
                _held: [Some(copy), definition].into_iter().flatten().collect(),
                scope: None,
            });
        }
        // Build outputs are on disk, so a commit that can be read in place is.
        let outputs_in_place = !super::build_outputs::declared(definition).is_empty()
            && self.in_place_for(examined, program, definition, files_only)?.is_some();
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
                limitations: vec![limitation::git_objects()],
                check: None,
                prepared: Vec::new(),
                build_outputs: Vec::new(),
                files: None,
                install_failed: false,
                borrowed: None,
                unprepared: None,
                _lent: Vec::new(),
                _lease: None,
                _scratch: Vec::new(),
                _held: Vec::new(),
                scope: None,
            });
        }
        let scripted = crate::extractors::script(definition).is_some();
        // The definition's program, from another revision: a copy of its own files, which nothing installs for, so the
        // extractor's imports resolve the working tree's installed packages, lent to it.
        let program_directory = |held: &mut Vec<Revision>, lent: &mut Vec<Lent>, notes: &mut Vec<Limitation>| -> Result<PathBuf> {
            if program.repository == examined.repository {
                return Ok(PathBuf::new());
            }
            if self.in_place(program)?.is_some() {
                return Ok(repository.clone());
            }
            let copy = self.materialize_noting(program, Some(&program_paths(definition)), Some(definition), notes)?;
            let root = copy.root().to_path_buf();
            if !scripted {
                lent.push(lending::lend(&repository, &root, &copy.files, None)?);
            }
            held.push(copy);
            Ok(root)
        };
        let mut held = Vec::new();
        let mut lent = Vec::new();
        if let Some(check) = self.in_place_for(examined, program, definition, files_only)? {
            let mut cwd = program_directory(&mut held, &mut lent, &mut notes)?;
            if cwd.as_os_str().is_empty() {
                cwd = repository.clone();
            }
            let tree = match &check {
                Check::WorkingTree(tree) => Some(tree.clone()),
                Check::Head { .. } => examined.tree.clone(),
            };
            let checkout = match &check {
                Check::WorkingTree(_) => InPlace::WorkingTree,
                Check::Head { untracked: false } => InPlace::Clean,
                Check::Head { untracked: true } => InPlace::Unmodified,
            };
            let files = Some(listing::files_list(&listing::on_disk(&repository, examined))?);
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
                limitations: [limitation::in_place(checkout)].into_iter().chain(notes).collect(),
                check: Some(check),
                prepared: Vec::new(),
                build_outputs: Vec::new(),
                files,
                install_failed: false,
                borrowed: None,
                unprepared: None,
                _lent: lent,
                _lease: None,
                _scratch: Vec::new(),
                _held: held,
                scope: None,
            });
        }
        // A custom extractor that reads only the revision's files needs nothing the environment prepares, nor a
        // workspace to keep it in: a copy of the commit is enough.
        if crate::environment::reads_files(definition) {
            let holds_program = (examined.repository == program.repository).then_some(definition);
            let copy = self.materialize_noting(examined, scoped_paths(examined, definition).as_deref(), holds_program, &mut notes)?;
            let (root, files) = (copy.root().to_path_buf(), listing::files_list(&copy.files)?);
            // Nothing is installed in it, so it borrows the working tree's installed packages for the extractor's imports;
            // a built-in composed by a script imports none.
            if !scripted {
                lent.push(lending::lend(&repository, &root, &copy.files, None)?);
            }
            held.push(copy);
            let cwd = program_directory(&mut held, &mut lent, &mut notes)?;
            return Ok(super::files_access::placement(examined, root, files, cwd, held, lent, notes));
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
        let scope = examined.scope(definition);
        let mut limitations = Vec::new();
        // Declared, but they run repository code, which runs only with --trust.
        let selected = super::unprepared::selected(definition, environment.as_ref());
        // The environment's steps prepare its packages, or else the run borrows or installs them as one plan says; without
        // a workspace there is nothing to plan, and the run fails saying how to get one.
        let plans = choice.strategy != crate::workspaces::Strategy::None && (selected.is_empty() || !self.trust);
        let plan = plans.then(|| self.plan_packages(examined, definition)).transpose()?;
        let installing = plan.as_ref().and_then(|plan| plan.installing(self));
        let strategy = holding_installs(choice.strategy, installing, scope.as_deref(), &mut limitations);
        let mut scratches = Vec::new();
        let (mode, source, strategy, root, records, lease, paths) = match strategy {
            crate::workspaces::Strategy::None => bail!(
                "This toolchain extractor needs commit {} checked out, and the workspace strategy is none ({}). {}",
                short(commit),
                choice.reason,
                without_workspace(&super::remedies::Remedies {
                    scope: scope.as_deref(),
                    declared: super::definition_scope(definition).is_some(),
                    clones: crate::workspaces::clones(&self.repository_root()?),
                })
            ),
            crate::workspaces::Strategy::Fresh => {
                let holds_program = (examined.repository == program.repository).then_some(definition);
                // A copy holding only the scope, when the whole is too large, holds what the run's install reads too.
                let paths = with_inputs(scoped_paths(examined, definition), installing, examined);
                let copy = self.materialize_noting(examined, paths.as_deref(), holds_program, &mut notes)?;
                let root = copy.root().to_path_buf();
                let files = copy.files.clone();
                held.push(copy);
                limitations.push(examined.materialized_limitation());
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
                limitations.push(limitation::workspace(lease.strategy.as_str()));
                let files = listing::on_disk(&lease.root, examined);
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
        let files = Some(listing::files_list(&paths)?);
        // Its dependencies: prepared there by the environment's steps, or
        // borrowed from the user's checkout.
        let unprepared = super::unprepared::steps(&selected, environment.as_ref(), self.trust);
        limitations.extend(super::unprepared::limitation(&selected, environment.as_ref(), self.trust));
        let dependencies = match &environment {
            Some(environment) if !selected.is_empty() && self.trust => {
                let keys = self.prepare_keys(examined, environment)?;
                let options = super::unprepared::options(&selected, environment);
                let outcomes =
                    crate::environment::prepare(self, &root, environment, &keys, &records, &options, &|event| self.progress(event))?;
                super::node_dependencies::Dependencies {
                    checkout: root.clone(),
                    prepared: outcomes
                        .iter()
                        .map(|outcome| json!({"id": outcome["id"], "key": outcome["key"]}))
                        .collect(),
                    ..Default::default()
                }
            }
            _ => self.node_dependencies(
                examined,
                commit,
                &root,
                &records,
                lease.as_ref(),
                &repository,
                plan.unwrap_or_default(),
            )?,
        };
        let fidelity = if unprepared.is_some() || dependencies.approximate {
            "approximate"
        } else {
            "exact"
        };
        limitations.extend(dependencies.limitations);
        let checkout = dependencies.checkout;
        let mut cwd = program_directory(&mut held, &mut lent, &mut notes)?;
        if cwd.as_os_str().is_empty() {
            cwd = root.clone();
        }
        limitations.extend(notes);
        // Borrowed dependencies, lent where Node resolves imports: never when the commit's own were installed or
        // prepared there. Last, so the placement holding the lease removes the links before releasing it; a leased
        // workspace records them, so the next lease removes any this run leaves.
        if checkout == repository {
            // A leased workspace may keep another commit's install where Node would resolve the run's imports first.
            limitations.extend(self.retained(examined, &root, &paths, lease.as_ref().map(|lease| &lease.records))?);
            let record = lease.as_ref().map(|lease| lease.lent.as_path());
            lent.push(lending::lend(&repository, &root, &paths, record)?);
        }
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
            prepared: dependencies.prepared,
            build_outputs: Vec::new(),
            files,
            install_failed: dependencies.install_failed,
            borrowed: dependencies.borrowed,
            unprepared,
            _lent: lent,
            _lease: lease,
            _scratch: scratches,
            _held: held,
            scope: None,
        })
    }

    /// [`Runner::materialize_within`], recording its note. When the copy holds
    /// `program`'s own files, each one it runs or declares must have been written.
    fn materialize_noting(
        &self,
        revision: &Revision,
        paths: Option<&[String]>,
        program: Option<&Value>,
        notes: &mut Vec<Limitation>,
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
}

/// What running a definition's extractor needs of the revision that defines
/// it: the definition directories, its declared sources, and the command's
/// arguments that are paths (relative to its project), repository-relative.
pub(super) fn program_paths(definition: &Value) -> Vec<String> {
    let mut paths: Vec<String> = super::definition_directories().into();
    paths.extend(crate::artifact::definition_sources(definition));
    for argument in definition["extractor"]["command"].as_array().into_iter().flatten().skip(1) {
        let argument = argument.as_str().unwrap_or_default();
        if crate::project::path_argument(argument)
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
        if crate::project::path_argument(argument)
            && let Ok(path) = crate::project::resolve(argument)
            && !path.is_empty()
        {
            paths.push(path);
        }
    }
    paths
}

/// The examined revision's paths a scoped definition needs: its scope, as the revision holds it, and its own files.
pub(super) fn scoped_paths(examined: &Revision, definition: &Value) -> Option<Vec<String>> {
    let mut paths = examined.scope(definition)?;
    paths.extend(program_paths(definition));
    paths.sort();
    paths.dedup();
    Some(paths)
}

/// `strategy`, unless it is a sparse checkout of `scope` (as the commit holds it) that doesn't hold a directory
/// `installing`, the run's install of the commit's Node packages, installs in: installing there would miss its
/// `package.json` and lockfile, so a full worktree is used, and `limitations` say so.
fn holding_installs(
    strategy: crate::workspaces::Strategy,
    installing: Option<&super::install::Install>,
    scope: Option<&[String]>,
    limitations: &mut Vec<Limitation>,
) -> crate::workspaces::Strategy {
    let (crate::workspaces::Strategy::Sparse, Some(scope), Some(install)) = (strategy, scope, installing) else {
        return strategy;
    };
    let outside = install.outside(scope);
    if outside.is_empty() {
        return strategy;
    }
    limitations.push(limitation::sparse_without_install(&outside));
    crate::workspaces::Strategy::Worktree
}

/// `paths`, a copy's paths, with the files `installing` reads ([`super::install::Install::inputs`]), which a copy of
/// only the scope would otherwise lack. The extractor's own scope stays as it is.
fn with_inputs(paths: Option<Vec<String>>, installing: Option<&super::install::Install>, examined: &Revision) -> Option<Vec<String>> {
    let mut paths = paths?;
    if let Some(install) = installing {
        paths.extend(install.inputs(examined));
        paths.sort();
        paths.dedup();
    }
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

/// Every way to extract a commit no workspace strategy may hold: see [`super::remedies`].
fn without_workspace(remedies: &super::remedies::Remedies<'_>) -> String {
    format!(
        "Extract it in place (check it out), reuse CI's extraction (--remote or --artifact DIR), or choose a strategy: {}",
        super::remedies::strategies(remedies)
    )
}
