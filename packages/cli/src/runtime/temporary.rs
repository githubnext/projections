//! A temporary directory per extraction that the runner owns. The extractor,
//! and the tools it runs with `TMPDIR`, `TMP` and `TEMP` passed on, put their
//! temporary files there. The runner removes it however the extractor ends,
//! including a timeout or cancellation that kills the extractor before it can
//! clean up. If a runner is itself killed, the next run removes what it left.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

/// Names start with this, then the runner's process ID.
const PREFIX: &str = "projections-extraction-";

/// The variables that name the temporary directory, on any platform.
const VARIABLES: [&str; 3] = ["TMPDIR", "TMP", "TEMP"];

pub(super) struct Temporary(PathBuf);

impl Temporary {
    /// A new private directory in `parent`, after removing those that runners
    /// no longer running left there. `None` when it can't be created: the
    /// extractor then runs without one, as it did before.
    pub(super) fn new(parent: &Path) -> Option<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        sweep(parent);
        let process = std::process::id();
        (0..100).find_map(|_| {
            let directory = parent.join(format!("{PREFIX}{process}-{}", NEXT.fetch_add(1, Ordering::SeqCst)));
            private(&directory).ok().map(|()| Self(directory))
        })
    }

    /// A new directory in `parent`, named in `environment`'s temporary directory variables.
    pub(super) fn within(parent: &Path, environment: &mut BTreeMap<String, String>) -> Option<Self> {
        let temporary = Self::new(parent)?;
        temporary.apply(environment);
        Some(temporary)
    }

    /// Points the extractor's temporary directory variables at this directory.
    fn apply(&self, environment: &mut BTreeMap<String, String>) {
        for name in VARIABLES {
            environment.insert(name.into(), self.0.to_string_lossy().into_owned());
        }
    }
}

/// Where an extractor's temporary directory goes: in the temporary directory
/// its environment names (one the definition grants), else the system's.
pub(super) fn parent(environment: &BTreeMap<String, String>) -> PathBuf {
    VARIABLES
        .iter()
        .find_map(|name| environment.get(*name))
        .map_or_else(std::env::temp_dir, PathBuf::from)
}

/// An extractor that ran out of disk space says so, and how much is left
/// where its temporary files go (`parent`), so a full disk isn't mistaken for
/// a broken extractor.
pub(super) fn disk_advice(error: anyhow::Error, parent: &Path) -> anyhow::Error {
    let said = match error.downcast_ref::<super::ProcessFailure>() {
        Some(failure) => format!("{} {}", failure.message, failure.stderr()),
        None => format!("{error:#}"),
    }
    .to_ascii_lowercase();
    if !["no space left on device", "not enough space on the disk"]
        .iter()
        .any(|words| said.contains(words))
    {
        return error;
    }
    let free = crate::workspaces::free_space(parent).map_or_else(|| "an unknown amount".to_owned(), crate::workspaces::gib);
    error.context(format!(
        "The disk is full: {free} is free in {}, where the extractor's temporary files go. Free some space and run it again",
        parent.display()
    ))
}

impl Drop for Temporary {
    fn drop(&mut self) {
        remove(&self.0);
    }
}

#[cfg(unix)]
fn private(directory: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o700).create(directory)
}

#[cfg(not(unix))]
fn private(directory: &Path) -> std::io::Result<()> {
    fs::create_dir(directory)
}

/// Removes `directory`, making read-only parts writable first if they stop it
/// (Go marks its module cache read-only).
fn remove(directory: &Path) {
    if fs::remove_dir_all(directory).is_ok() || !directory.exists() {
        return;
    }
    writable(directory);
    let _ = fs::remove_dir_all(directory);
}

fn writable(path: &Path) {
    let Ok(metadata) = fs::symlink_metadata(path) else { return };
    if metadata.file_type().is_symlink() {
        return;
    }
    let mut permissions = metadata.permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    let _ = fs::set_permissions(path, permissions);
    if metadata.is_dir() {
        for entry in fs::read_dir(path).into_iter().flatten().flatten() {
            writable(&entry.path());
        }
    }
}

/// Removes the directories in `parent` whose runner is no longer running.
fn sweep(parent: &Path) {
    let own = std::process::id();
    for entry in fs::read_dir(parent).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let Some(process) = name
            .to_str()
            .and_then(|name| name.strip_prefix(PREFIX))
            .and_then(|rest| rest.split_once('-'))
            .and_then(|(process, _)| process.parse::<u32>().ok())
        else {
            continue;
        };
        if process != own && !running(process, &entry.path()) {
            remove(&entry.path());
        }
    }
}

/// Whether the runner with process ID `process` may still be using `directory`.
#[cfg(unix)]
fn running(process: u32, _directory: &Path) -> bool {
    let Ok(process) = i32::try_from(process) else { return false };
    // Signal 0 only checks: EPERM means it runs as another user.
    unsafe { libc::kill(process, 0) == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM) }
}

/// Without a cheap liveness check, a directory untouched for a day is abandoned.
#[cfg(not(unix))]
fn running(_process: u32, directory: &Path) -> bool {
    fs::metadata(directory)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|modified| modified.elapsed().ok())
        .is_none_or(|age| age < std::time::Duration::from_secs(24 * 60 * 60))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_directory_is_private_named_in_the_environment_and_removed() {
        let parent = tempfile::tempdir().unwrap();
        let temporary = Temporary::new(parent.path()).unwrap();
        let directory = temporary.0.clone();
        assert!(directory.is_dir());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&directory).unwrap().permissions().mode() & 0o777, 0o700);
        }
        let mut environment = BTreeMap::new();
        temporary.apply(&mut environment);
        assert_eq!(environment["TMPDIR"], directory.to_string_lossy());
        assert_eq!(environment["TEMP"], environment["TMP"]);
        // What a killed tool leaves, read-only parts included.
        let left = directory.join("go-build123/b001");
        fs::create_dir_all(&left).unwrap();
        fs::write(left.join("a.out"), "binary").unwrap();
        let mut permissions = fs::metadata(&left).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&left, permissions).unwrap();
        drop(temporary);
        assert!(!directory.exists());
    }

    #[cfg(unix)]
    #[test]
    fn directories_of_runners_no_longer_running_are_removed() {
        let parent = tempfile::tempdir().unwrap();
        // A process that has exited, so its ID names no running process (for now).
        let mut child = std::process::Command::new("true").spawn().unwrap();
        let gone = child.id();
        child.wait().unwrap();
        let abandoned = parent.path().join(format!("{PREFIX}{gone}-0"));
        let live = parent.path().join(format!("{PREFIX}1-0"));
        let unrelated = parent.path().join("go-build42");
        for directory in [&abandoned, &live, &unrelated] {
            fs::create_dir(directory).unwrap();
        }
        let temporary = Temporary::new(parent.path()).unwrap();
        assert!(!abandoned.exists());
        assert!(live.exists(), "process 1 is always running");
        assert!(unrelated.exists());
        assert!(temporary.0.exists());
    }
}
