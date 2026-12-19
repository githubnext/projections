//! What a leased workspace keeps of the runner's own installs between runs: each `node_modules` an install of a
//! commit's Node packages put there, recorded with the lockfile it was installed from. A later run that borrows the
//! working tree's packages may use one only when that lockfile is the same in the commit and the working tree; any
//! other `node_modules` where Node would resolve its imports (another commit's install, a declared prepare step's, one
//! no record explains) is removed before the working tree's are lent, so what Node loads is what the run says it
//! borrowed.

use std::{
    collections::BTreeSet,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use serde_json::{Value, json};

use crate::{
    runtime::{Runner, revision::Revision},
    workspaces::Lease,
};

/// One install the runner made in a leased workspace: the directory it ran in (repository-relative, `""` for the
/// root), and the lockfile and Git blob it installed from.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::runtime) struct Install {
    pub(in crate::runtime) directory: String,
    pub(in crate::runtime) lockfile: String,
    pub(in crate::runtime) blob: String,
}

/// What [`settle`] left: the `node_modules` kept, repository-relative, each with the lockfile it was installed from.
pub(in crate::runtime) struct Settled {
    pub(in crate::runtime) kept: Vec<(String, String)>,
    /// Whether it removed any: what was prepared there is due again.
    pub(in crate::runtime) removed: bool,
}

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

/// Forgets the installs in the directories of `due`, about to install there: until one succeeds, what is there is
/// unexplained. Nothing is recorded outside a leased workspace (`lease`).
pub(in crate::runtime) fn installing(lease: Option<&Lease>, due: &[Install]) -> Result<()> {
    let Some(record) = lease.map(|lease| lease.installed.as_path()) else {
        return Ok(());
    };
    let installs = load(record);
    let kept: Vec<Install> = installs
        .iter()
        .filter(|install| !due.iter().any(|new| new.directory == install.directory))
        .cloned()
        .collect();
    if kept.len() == installs.len() {
        Ok(())
    } else {
        save(record, &kept)
    }
}

/// Records `done`, installs that succeeded in the leased workspace `lease`, in place of any earlier in the same
/// directories.
pub(in crate::runtime) fn installed(lease: Option<&Lease>, done: &[Install]) -> Result<()> {
    let Some(record) = lease.map(|lease| lease.installed.as_path()) else {
        return Ok(());
    };
    record_installed(record, done)
}

/// Records `done` at `record`, in place of any earlier in the same directories.
pub(super) fn record_installed(record: &Path, done: &[Install]) -> Result<()> {
    let mut installs: Vec<Install> = load(record)
        .into_iter()
        .filter(|install| !done.iter().any(|new| new.directory == install.directory))
        .collect();
    installs.extend(done.iter().cloned());
    save(record, &installs)
}

/// The install recorded at `installs` that made a `node_modules` in `directory`: the nearest at or above it (npm, Yarn
/// and pnpm workspaces put one in each workspace package too).
fn explaining<'a>(installs: &'a [Install], directory: &str) -> Option<&'a Install> {
    installs
        .iter()
        .filter(|install| {
            install.directory.is_empty()
                || directory == install.directory
                || directory.strip_prefix(&install.directory).is_some_and(|rest| rest.starts_with('/'))
        })
        .max_by_key(|install| install.directory.len())
}

/// Prepares the leased workspace at `root`, whose installs are recorded at `record`, for a run that borrows the
/// working tree's packages: each `node_modules` where Node resolves the imports of `files` (in a directory holding one,
/// or above it) that isn't the revision's own is kept only when an install recorded explains it and `matches` (given
/// its lockfile and blob) says its lockfile is the one the run uses. Any other is removed, never following a link, and
/// only through the workspace's own directories; one reached through a link is left alone, as lending leaves it.
/// Fails when one can't be removed: Node would load it while the run says the packages were borrowed.
pub(in crate::runtime) fn settle(root: &Path, files: &[String], record: &Path, matches: impl Fn(&str, &str) -> bool) -> Result<Settled> {
    let tracked = |modules: &str| {
        let inside = format!("{modules}/");
        files.iter().any(|file| file == modules || file.starts_with(&inside))
    };
    let mut installs = load(record);
    let mut settled = Settled {
        kept: Vec::new(),
        removed: false,
    };
    let mut seen = BTreeSet::new();
    let mut stale: Vec<(PathBuf, Option<Install>)> = Vec::new();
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
            // An install makes directories: a link (or a file) there is no install's.
            let real = metadata.is_dir() && !metadata.is_symlink();
            match explaining(&installs, &relative).filter(|_| real) {
                Some(install) if matches(&install.lockfile, &install.blob) => {
                    settled.kept.push((modules, install.lockfile.clone()));
                }
                install => stale.push((path, install.cloned())),
            }
        }
    }
    for (path, install) in stale {
        remove(&path)?;
        settled.removed = true;
        if let Some(install) = install {
            installs.retain(|recorded| *recorded != install);
        }
    }
    if settled.removed {
        save(record, &installs)?;
    }
    settled.kept.sort();
    Ok(settled)
}

impl Runner {
    /// Settles the leased workspace at `root` ([`settle`]) for a run of `examined` that borrows the working tree's
    /// packages, its imports from `files`: an install there is kept only when its lockfile is the same in the commit
    /// and the working tree. When one is removed, everything prepared there is due again. What its limitations say
    /// about those kept.
    pub(in crate::runtime) fn retained(
        &self,
        examined: &Revision,
        root: &Path,
        files: &[String],
        lease: Option<&Lease>,
        records: &crate::environment::Records,
    ) -> Result<Option<String>> {
        let Some(lease) = lease else {
            return Ok(None);
        };
        let differing = self.borrowed_lockfiles(examined)?;
        let settled = settle(root, files, &lease.installed, |lockfile, blob| {
            !differing.iter().any(|path| path == lockfile) && examined.entries.get(lockfile).and_then(|(_, id)| id.as_deref()) == Some(blob)
        })?;
        if settled.removed {
            records.forget()?;
        }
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
