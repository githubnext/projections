//! What a leased workspace keeps of the runner's own installs between runs: each `node_modules` an install of a
//! commit's Node packages put there, recorded beside its prepare runs ([`Records::installs`]) with the lockfile it was
//! installed from, and forgotten whenever any prepare step runs there, since a step may change it. A later run that
//! borrows the working tree's packages may use one only when that lockfile is the same in the commit and the working
//! tree; any other `node_modules` where Node would resolve its imports (another commit's install, a declared prepare
//! step's, a workspace package's, one no record explains) is removed before the working tree's are lent, so what Node
//! loads is what the run says it borrowed.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use super::cleanup;
use crate::{
    environment::Records,
    runtime::{Runner, install::LOCKFILES, revision::Revision},
};

/// One install the runner made in a leased workspace: the directory it ran in (repository-relative, `""` for the
/// root), and the lockfile and Git blob it installed from.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::runtime) struct Install {
    pub(in crate::runtime) directory: String,
    pub(in crate::runtime) lockfile: String,
    pub(in crate::runtime) blob: String,
}

/// What [`settle`] kept: each `node_modules`, repository-relative, with the lockfile it was installed from; and each
/// `node_modules` the revision tracks files in that it removed what earlier runs left from.
pub(in crate::runtime) struct Settled {
    pub(in crate::runtime) kept: Vec<(String, String)>,
    pub(in crate::runtime) cleared: Vec<String>,
}

/// The `node_modules` [`settle`] removes: where it is, and the directory holding it, repository-relative.
type Stale = Vec<(PathBuf, String)>;

/// What [`sort`] finds: the `node_modules` kept, with their lockfiles; what is stale; and the revision's own
/// `node_modules` that hold some of it.
type Sorted = (Vec<(String, String)>, Stale, Vec<String>);

impl Settled {
    /// What a run's limitations say about the installs kept, and the revision's own `node_modules` cleared.
    pub(in crate::runtime) fn limitations(&self) -> Vec<String> {
        let mut limitations = Vec::new();
        if !self.cleared.is_empty() {
            limitations.push(format!(
                "This commit tracks files in {}: packages an earlier run left there were removed.",
                self.cleared.join(", ")
            ));
        }
        if self.kept.is_empty() {
            return limitations;
        }
        let named: Vec<String> = self
            .kept
            .iter()
            .map(|(modules, lockfile)| format!("{modules} ({lockfile})"))
            .collect();
        limitations.push(format!(
            "Node packages in {} are this workspace's own, installed by an earlier run with scripts disabled from a lockfile identical to this commit's and the working tree's; elsewhere they were borrowed from the working tree.",
            named.join(", ")
        ));
        limitations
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
/// one, or above it), reached through the workspace's own directories and not the revision's own files (though what
/// earlier runs left in one the revision tracks is stale): kept, with
/// the lockfile of the install in its directory recorded in `installs` that `matches` (given its lockfile and blob),
/// or stale. An install accounts only for the `node_modules` in its own directory: a workspace package's, or an
/// independent project's below it, is another's, or none's.
fn sort(root: &Path, files: &[String], installs: &[Install], matches: impl Fn(&str, &str) -> bool) -> Result<Sorted> {
    let listed = Tracked::of(files);
    let tracked = |modules: &str| listed.holds(modules);
    let (mut kept, mut stale, mut cleared) = (Vec::new(), Vec::new(), Vec::new());
    let mut keeping: Vec<PathBuf> = Vec::new();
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
            let relative = super::slashed(at);
            let mut modules = if relative.is_empty() {
                "node_modules".to_owned()
            } else {
                format!("{relative}/node_modules")
            };
            let path = root.join(at).join("node_modules");
            let Ok(metadata) = fs::symlink_metadata(&path) else {
                continue;
            };
            // The revision may track it under another case, which a case-insensitive file system holds as this one.
            if !tracked(&modules)
                && let Some(cased) = listed.cased(&modules, root, &path)
            {
                modules = cased;
            }
            // An install makes a directory: a link (or a file) there is no install's.
            let real = metadata.is_dir() && !metadata.is_symlink();
            let install = installs.iter().find(|install| install.directory == relative).filter(|_| real);
            match install {
                Some(install) if matches(&install.lockfile, &install.blob) => {
                    keeping.push(path);
                    kept.push((modules, install.lockfile.clone()));
                }
                // The revision's own node_modules stays, but not what earlier runs left in it beside its files.
                _ if tracked(&modules) => {
                    if real {
                        let mut found = Vec::new();
                        untracked(root, &path, &modules, &listed, &mut found)?;
                        if !found.is_empty() {
                            cleared.push(modules);
                        }
                        stale.extend(found.into_iter().map(|path| (path, relative.clone())));
                    }
                }
                _ => stale.push((path, relative)),
            }
        }
    }
    // A node_modules generated output beside it may load first, where the revision tracks nothing.
    let current = |relative: &str, path: &Path| {
        let real = fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir() && !metadata.is_symlink());
        installs
            .iter()
            .find(|install| real && install.directory == relative && matches(&install.lockfile, &install.blob))
            .map(|install| install.lockfile.clone())
    };
    let (generated, preserved) = ignored(root, &seen, current)?;
    stale.extend(generated);
    kept.extend(preserved);
    // What is inside a kept node_modules is that install's, its packages' own node_modules included (where npm nests
    // their dependencies), not what earlier runs left: told by identity, as a case-insensitive file system may spell
    // the same directory two ways.
    let identity = |path: &Path| cleanup::identity(path);
    let keeping: Vec<_> = keeping.iter().filter_map(|path| identity(path)).collect();
    stale.retain(|(path, _)| {
        !path
            .ancestors()
            .take_while(|ancestor| ancestor.starts_with(root) && *ancestor != root)
            .any(|ancestor| identity(ancestor).is_some_and(|found| keeping.contains(&found)))
    });
    kept.sort();
    cleared.sort();
    Ok((kept, stale, cleared))
}

/// The revision's files, as given and lowercase (`file` by its lowercase path).
pub(super) struct Tracked<'a> {
    files: BTreeSet<&'a str>,
    folded: BTreeMap<String, &'a str>,
}

impl<'a> Tracked<'a> {
    pub(super) fn of(files: &'a [String]) -> Self {
        Self {
            files: files.iter().map(String::as_str).collect(),
            folded: files.iter().map(|file| (file.to_lowercase(), file.as_str())).collect(),
        }
    }

    /// Whether the revision holds `path` or a file inside it.
    fn holds(&self, path: &str) -> bool {
        let inside = format!("{path}/");
        self.files.contains(path)
            || self
                .files
                .range(inside.as_str()..)
                .next()
                .is_some_and(|file| file.starts_with(&inside))
    }

    /// The revision's own name for `inner` (`entry` on disk) when the revision tracks it, or a file inside it, under
    /// another case and the file system holds that name, from the workspace's `root`, as the same file as `entry`: a
    /// case-insensitive one does. On a case-sensitive one, differently cased names are different files.
    fn cased(&self, inner: &str, root: &Path, entry: &Path) -> Option<String> {
        let key = inner.to_lowercase();
        let inside = format!("{key}/");
        let file = self.folded.get(&key).or_else(|| {
            self.folded
                .range(inside.clone()..)
                .next()
                .filter(|(folded, _)| folded.starts_with(&inside))
                .map(|(_, file)| file)
        })?;
        let named = file.split('/').take(inner.split('/').count()).collect::<Vec<_>>().join("/");
        let ours = cleanup::identity(&root.join(&named))?;
        let same = cleanup::identity(entry) == Some(ours);
        same.then_some(named)
    }
}

/// What the revision's own directory at `path` (`relative`, repository-relative, inside a `node_modules` of the workspace
/// at `root`) holds that it
/// doesn't track (`listed` says what it does), into `found`: what earlier runs left there. A directory holding tracked
/// files is searched in turn, never through a link; one that can't be read fails, as what it holds may be loaded.
fn untracked(root: &Path, path: &Path, relative: &str, listed: &Tracked<'_>, found: &mut Vec<PathBuf>) -> Result<()> {
    let unreadable = || format!("Cannot read {}, which may hold packages an earlier run left", path.display());
    // Another file system mounted here isn't the workspace's to clear, and what it holds may be loaded.
    if cleanup::device(path) != cleanup::device(root) || super::mounts::mounted_at(root, path) {
        bail!(unremovable(path));
    }
    for entry in fs::read_dir(path).with_context(unreadable)? {
        let entry = entry.with_context(unreadable)?;
        let mut inner = format!("{relative}/{}", entry.file_name().to_string_lossy());
        if !listed.holds(&inner)
            && let Some(cased) = listed.cased(&inner, root, &entry.path())
        {
            inner = cased;
        }
        if listed.files.contains(inner.as_str()) {
            continue;
        }
        if listed.holds(&inner) && entry.file_type().with_context(unreadable)?.is_dir() {
            untracked(root, &entry.path(), &inner, listed, found)?;
        } else {
            found.push(entry.path());
        }
    }
    Ok(())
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
    let (kept, stale, cleared) = sort(root, files, &installs, matches)?;
    if !stale.is_empty() {
        records.forget()?;
        installs.retain(|install| !stale.iter().any(|(_, directory)| *directory == install.directory));
        save(&record, &installs)?;
    }
    for (path, _) in &stale {
        remove(root, path)?;
    }
    Ok(Settled { kept, cleared })
}

impl Runner {
    /// Settles the leased workspace at `root` ([`settle`]), whose prepare runs are recorded in `records`, for a run of
    /// `examined` that borrows the working tree's packages, its imports from `files`: an install there is kept only
    /// when its lockfile is the same in the commit and the working tree. What its limitations say about it.
    pub(in crate::runtime) fn retained(
        &self,
        examined: &Revision,
        root: &Path,
        files: &[String],
        records: Option<&Records>,
    ) -> Result<Vec<String>> {
        let Some(records) = records else {
            return Ok(Vec::new());
        };
        let differing = self.borrowed_lockfiles(examined)?;
        let held = |path: &str| examined.entries.get(path).and_then(|(_, id)| id.clone());
        let settled = settle(root, files, records, |lockfile, blob| current(lockfile, blob, held, &differing))?;
        Ok(settled.limitations())
    }
}

/// Whether an install from `lockfile` at `blob` is one from what the run uses: the lockfile its directory's install
/// reads in the commit (the first there by [`LOCKFILES`] precedence; `held` gives a path's blob in the commit), at that
/// blob, with no lockfile in that directory differing from the working tree's (`differing`).
fn current(lockfile: &str, blob: &str, held: impl Fn(&str) -> Option<String>, differing: &[String]) -> bool {
    let directory = lockfile.rsplit_once('/').map_or("", |(directory, _)| directory);
    let at = |name: &str| {
        if directory.is_empty() {
            name.to_owned()
        } else {
            format!("{directory}/{name}")
        }
    };
    let chosen = LOCKFILES.iter().map(|name| at(name)).find(|path| held(path).is_some());
    chosen.as_deref() == Some(lockfile)
        && held(lockfile).as_deref() == Some(blob)
        && LOCKFILES.iter().all(|name| !differing.contains(&at(name)))
}

/// Removes what is at `path`, in the workspace at `root`: a link or file itself, a directory with what it holds, never
/// what a link in it points to nor another file system mounted in it ([`cleanup::remove_entry`]). Every directory on
/// the way to it is checked again first, as one may have become a link since it was found.
fn remove(root: &Path, path: &Path) -> Result<()> {
    let on_the_way = path.strip_prefix(root).ok().and_then(Path::parent);
    if !on_the_way.is_some_and(|parent| super::within(root, parent)) || super::mounts::mounted_on_the_way(root, path).is_some() {
        bail!(unremovable(path));
    }
    // A link itself, never its target; a directory with what it holds, never past another file system mounted in it.
    match cleanup::remove_entry(path, cleanup::device(root)) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error).with_context(|| unremovable(path)),
        _ => Ok(()),
    }
}

/// Why a run that borrows can't go ahead: what is at `path` stays, and Node would load it.
fn unremovable(path: &Path) -> String {
    format!(
        "Packages left in the workspace at {} couldn't be removed, so Node would load them rather than the working tree's this run borrows. Run `projections workspace clean`, which removes the workspace",
        path.display()
    )
}

mod discovery;

use discovery::ignored;
pub(super) use discovery::only_tracked;

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::current;

    /// An install is from what the run uses only while its lockfile is still the one its directory's install reads,
    /// unchanged, and no lockfile beside it differs from the working tree's.
    #[test]
    fn an_install_is_current_only_from_the_lockfile_its_directory_reads() {
        let commit =
            |paths: &[&str]| -> BTreeMap<String, String> { paths.iter().map(|path| ((*path).to_owned(), "same".to_owned())).collect() };
        let check = |held: &BTreeMap<String, String>, lockfile: &str, differing: &[&str]| {
            let differing: Vec<String> = differing.iter().map(|path| (*path).to_owned()).collect();
            current(lockfile, "same", |path| held.get(path).cloned(), &differing)
        };
        assert!(check(&commit(&["app/package-lock.json"]), "app/package-lock.json", &[]));
        // A shrinkwrap added beside it takes precedence: the package-lock install isn't what the run would read.
        let both = commit(&["app/package-lock.json", "app/npm-shrinkwrap.json"]);
        assert!(!check(&both, "app/package-lock.json", &[]));
        // Nor is one whose directory has a lockfile that differs from the working tree's.
        assert!(!check(
            &commit(&["package-lock.json"]),
            "package-lock.json",
            &["npm-shrinkwrap.json"]
        ));
        assert!(!check(&commit(&["package-lock.json"]), "package-lock.json", &["package-lock.json"]));
        let other = BTreeMap::from([("package-lock.json".to_owned(), "other".to_owned())]);
        assert!(!check(&other, "package-lock.json", &[]));
    }

    /// A stale `node_modules` that is a link to a directory (or a junction), or a real one holding a junction, goes
    /// without what it points to.
    #[cfg(windows)]
    mod windows {
        use std::{fs, path::Path, process::Command};

        use crate::{environment::Records, runtime::lending::retained::settle};

        /// A directory outside the workspace, holding a file, that a link in it points to.
        fn outside() -> tempfile::TempDir {
            let outside = tempfile::tempdir().unwrap();
            fs::write(outside.path().join("kept.txt"), "").unwrap();
            outside
        }

        fn junction(link: &Path, target: &Path) {
            let made = Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(link)
                .arg(target)
                .output()
                .unwrap();
            assert!(made.status.success(), "{made:?}");
        }

        /// Settles `copy` for a run reading `index.js`, with no install recorded.
        fn settled(copy: &Path) {
            let slot = tempfile::tempdir().unwrap();
            settle(copy, &["index.js".to_owned()], &Records::new(slot.path().to_path_buf()), |_, _| {
                false
            })
            .unwrap();
        }

        #[test]
        fn a_stale_directory_link_goes_without_its_target() {
            let (copy, outside) = (tempfile::tempdir().unwrap(), outside());
            if let Err(error) = std::os::windows::fs::symlink_dir(outside.path(), copy.path().join("node_modules")) {
                eprintln!("skipped: can't create a directory symlink here ({error})");
                return;
            }
            settled(copy.path());
            assert!(fs::symlink_metadata(copy.path().join("node_modules")).is_err());
            assert!(outside.path().join("kept.txt").is_file());
        }

        #[test]
        fn a_stale_junction_goes_without_its_target() {
            let (copy, outside) = (tempfile::tempdir().unwrap(), outside());
            junction(&copy.path().join("node_modules"), outside.path());
            settled(copy.path());
            assert!(fs::symlink_metadata(copy.path().join("node_modules")).is_err());
            assert!(outside.path().join("kept.txt").is_file());
        }

        #[test]
        fn a_junction_inside_a_stale_node_modules_goes_without_its_target() {
            let (copy, outside) = (tempfile::tempdir().unwrap(), outside());
            fs::create_dir_all(copy.path().join("node_modules")).unwrap();
            junction(&copy.path().join("node_modules").join("dep"), outside.path());
            settled(copy.path());
            assert!(fs::symlink_metadata(copy.path().join("node_modules")).is_err());
            assert!(outside.path().join("kept.txt").is_file());
        }
    }
}
