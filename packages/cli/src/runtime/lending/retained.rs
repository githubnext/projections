//! What a leased workspace keeps of the runner's own installs between runs: each `node_modules` an install of a
//! commit's Node packages put there, recorded beside its prepare runs ([`Records::installs`]) with the lockfile it was
//! installed from, and forgotten whenever any prepare step runs there, since a step may change it. A later run that
//! borrows the working tree's packages may use one only when that lockfile is the same in the commit and the working
//! tree; any other `node_modules` where Node would resolve its imports (another commit's install, a declared prepare
//! step's, a workspace package's, one no record explains) is removed before the working tree's are lent, so what Node
//! loads is what the run says it borrowed.

use std::{
    collections::BTreeSet,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use serde_json::{Value, json};

use crate::{
    environment::Records,
    runtime::{Runner, revision::Revision},
};

/// One install the runner made in a leased workspace: the directory it ran in (repository-relative, `""` for the
/// root), and the lockfile and Git blob it installed from.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::runtime) struct Install {
    pub(in crate::runtime) directory: String,
    pub(in crate::runtime) lockfile: String,
    pub(in crate::runtime) blob: String,
}

/// What [`settle`] kept: each `node_modules`, repository-relative, with the lockfile it was installed from.
pub(in crate::runtime) struct Settled {
    pub(in crate::runtime) kept: Vec<(String, String)>,
}

/// The `node_modules` [`settle`] removes: where it is, and the directory holding it, repository-relative.
type Stale = Vec<(PathBuf, String)>;

impl Settled {
    /// What a run's limitations say about the installs kept.
    pub(in crate::runtime) fn limitation(&self) -> Option<String> {
        if self.kept.is_empty() {
            return None;
        }
        let named: Vec<String> = self
            .kept
            .iter()
            .map(|(modules, lockfile)| format!("{modules} ({lockfile})"))
            .collect();
        Some(format!(
            "Node packages in {} are this workspace's own, installed by an earlier run with scripts disabled from a lockfile identical to this commit's and the working tree's; elsewhere they were borrowed from the working tree.",
            named.join(", ")
        ))
    }
}

/// The installs recorded at `record`; none when it is missing or unreadable, so nothing is explained.
fn load(record: &Path) -> Vec<Install> {
    let listed: Vec<Value> = fs::read(record)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    listed
        .iter()
        .filter_map(|entry| {
            Some(Install {
                directory: entry["directory"].as_str()?.to_owned(),
                lockfile: entry["lockfile"].as_str()?.to_owned(),
                blob: entry["blob"].as_str()?.to_owned(),
            })
        })
        .collect()
}

/// Writes `installs` to `record`, whole or not at all.
fn save(record: &Path, installs: &[Install]) -> Result<()> {
    let listed: Vec<Value> = installs
        .iter()
        .map(|install| json!({"directory": install.directory, "lockfile": install.lockfile, "blob": install.blob}))
        .collect();
    let partial = record.with_extension("json.partial");
    fs::write(&partial, serde_json::to_vec(&listed)?)?;
    fs::rename(&partial, record).with_context(|| format!("Cannot record the workspace's installs in {}", record.display()))
}

/// Forgets the installs recorded beside `records` ([`Records::installs`]): a prepare step is about to run there, and
/// may change what they installed.
pub(crate) fn forget(records: &Records) -> Result<()> {
    let record = records.installs();
    match fs::remove_file(&record) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(error).with_context(|| format!("Cannot forget the installs recorded in {}", record.display()))
        }
        _ => Ok(()),
    }
}

/// Records `done`, installs that ran and succeeded in a leased workspace whose prepare runs are recorded in
/// `records`, in place of any earlier in the same directories. Nothing is recorded outside one.
pub(in crate::runtime) fn installed(records: Option<&Records>, done: &[Install]) -> Result<()> {
    let Some(record) = records.map(Records::installs).filter(|_| !done.is_empty()) else {
        return Ok(());
    };
    let mut installs: Vec<Install> = load(&record)
        .into_iter()
        .filter(|install| !done.iter().any(|new| new.directory == install.directory))
        .collect();
    installs.extend(done.iter().cloned());
    save(&record, &installs)
}

/// Each `node_modules` in the workspace at `root` where Node resolves the imports of `files` (in a directory holding
/// one, or above it), reached through the workspace's own directories and not the revision's own files: kept, with
/// the lockfile of the install in its directory recorded in `installs` that `matches` (given its lockfile and blob),
/// or stale. An install accounts only for the `node_modules` in its own directory: a workspace package's, or an
/// independent project's below it, is another's, or none's.
fn sort(root: &Path, files: &[String], installs: &[Install], matches: impl Fn(&str, &str) -> bool) -> (Vec<(String, String)>, Stale) {
    let tracked = |modules: &str| {
        let inside = format!("{modules}/");
        files.iter().any(|file| file == modules || file.starts_with(&inside))
    };
    let (mut kept, mut stale) = (Vec::new(), Vec::new());
    let mut seen = BTreeSet::new();
    for path in files {
        let mut directory = Path::new(path).parent();
        while let Some(at) = directory {
            if !seen.insert(at.to_path_buf()) {
                break;
            }
            directory = at.parent();
            if !super::within(root, at) {
                continue;
            }
            let relative = at.to_string_lossy().replace('\\', "/");
            let modules = if relative.is_empty() {
                "node_modules".to_owned()
            } else {
                format!("{relative}/node_modules")
            };
            let path = root.join(&modules);
            let Ok(metadata) = fs::symlink_metadata(&path) else {
                continue;
            };
            if tracked(&modules) {
                continue;
            }
            // An install makes a directory: a link (or a file) there is no install's.
            let install = installs
                .iter()
                .find(|install| install.directory == relative)
                .filter(|_| metadata.is_dir() && !metadata.is_symlink());
            match install {
                Some(install) if matches(&install.lockfile, &install.blob) => kept.push((modules, install.lockfile.clone())),
                _ => stale.push((path, relative)),
            }
        }
    }
    kept.sort();
    (kept, stale)
}

/// Prepares the leased workspace at `root`, whose prepare runs are recorded in `records`, for a run that borrows the
/// working tree's packages: each `node_modules` where Node resolves the imports of `files` is kept only when the
/// install recorded in its directory `matches` the lockfile the run uses ([`sort`]); any other is removed, never
/// following a link, and only through the workspace's own directories. Before anything is removed, everything prepared
/// there is made due again and the installs removed are unrecorded, so a removal that stops part way leaves nothing
/// current. Fails when one can't be removed: Node would load it while the run says the packages were borrowed.
pub(in crate::runtime) fn settle(
    root: &Path,
    files: &[String],
    records: &Records,
    matches: impl Fn(&str, &str) -> bool,
) -> Result<Settled> {
    let record = records.installs();
    let mut installs = load(&record);
    let (kept, stale) = sort(root, files, &installs, matches);
    if !stale.is_empty() {
        records.forget()?;
        installs.retain(|install| !stale.iter().any(|(_, directory)| *directory == install.directory));
        save(&record, &installs)?;
    }
    for (path, _) in &stale {
        remove(path)?;
    }
    Ok(Settled { kept })
}

impl Runner {
    /// Settles the leased workspace at `root` ([`settle`]), whose prepare runs are recorded in `records`, for a run of
    /// `examined` that borrows the working tree's packages, its imports from `files`: an install there is kept only
    /// when its lockfile is the same in the commit and the working tree. What its limitations say about those kept.
    pub(in crate::runtime) fn retained(
        &self,
        examined: &Revision,
        root: &Path,
        files: &[String],
        records: Option<&Records>,
    ) -> Result<Option<String>> {
        let Some(records) = records else {
            return Ok(None);
        };
        let differing = self.borrowed_lockfiles(examined)?;
        let settled = settle(root, files, records, |lockfile, blob| {
            !differing.iter().any(|path| path == lockfile) && examined.entries.get(lockfile).and_then(|(_, id)| id.as_deref()) == Some(blob)
        })?;
        Ok(settled.limitation())
    }
}

/// Removes what is at `path`: a link or file itself, a directory with what it holds, never what a link in it points to.
fn remove(path: &Path) -> Result<()> {
    let removed = match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() && !metadata.is_symlink() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(error) => Err(error),
    };
    match removed {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error).with_context(|| {
            format!(
                "A workspace holds packages installed for another commit at {}, which couldn't be removed, so Node would load them rather than the working tree's this run borrows. Run `projections workspace clean`, which removes the workspace",
                path.display()
            )
        }),
        _ => Ok(()),
    }
}
