//! The inputs of a renderer's last successful build, saved in the per-user cache so a view that shows its projection
//! again, in this service or a later one, knows whether its bundle was built from the sources as they are.
//!
//! A run that starts writing a bundle first claims the package's record: the record becomes unfinished, owned by that
//! run. Only the run that still owns it publishes the digest of the sources it built from, and of the bundle as it
//! left it, once it succeeds, so a failed, interrupted or superseded run leaves it unfinished, and a bundle with an
//! unfinished record is never current. Nor is a bundle that differs from the one published: whatever wrote it since
//! (a build whose claim couldn't be saved, another service's older build), it isn't what those sources built.
//! Claims and publications for one package are serialized by a lock file, across services too.
//!
//! Two builds of one package can overlap (two projections, or two services, sharing it), and then neither bundle can
//! be trusted: either may have written last. Each build process holds an exclusive lock on its own writer file for as
//! long as it runs, and a claim made while another package writer's file is locked is overlapped, which never
//! publishes; the next view builds alone. A writer that died released its lock with it, so its file is stale and is
//! removed. A record names the renderer package's absolute path and is written atomically; anything unreadable or in
//! another format is no record.

use std::{
    fs::{File, TryLockError},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::SystemTime,
};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::constants::{RECORD_NAME_LENGTH, RECORD_VERSION, WRITER_EXTENSION};

/// A package's saved record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Record {
    /// Its last run that wrote the bundle built it from sources with this digest, leaving a bundle with that one.
    Built { sources: String, bundle: String },
    /// A run started writing its bundle and hasn't succeeded (yet).
    Unfinished,
}

/// Distinguishes this process's claims and staging files.
static SEQUENCE: AtomicU64 = AtomicU64::new(0);

/// The name a package's record and writer files share.
pub(super) fn name(package: &Path) -> String {
    let digest = format!("{:x}", Sha256::digest(package.as_os_str().as_encoded_bytes()));
    digest[..RECORD_NAME_LENGTH].to_owned()
}

fn file(directory: &Path, package: &Path) -> PathBuf {
    directory.join(format!("{}.json", name(package)))
}

fn writer_file(directory: &Path, package: &Path, writer: &str) -> PathBuf {
    directory.join(format!("{}.{writer}.{WRITER_EXTENSION}", name(package)))
}

/// A build process writing a package's bundle, for as long as it lives: its writer file, locked.
pub(super) struct Writer {
    _lock: File,
    path: PathBuf,
}

impl Drop for Writer {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Marks `writer` (unique among the package's writers) as writing the package's bundle until it's dropped.
pub(super) fn writer(directory: &Path, package: &Path, writer: &str) -> std::io::Result<Writer> {
    std::fs::create_dir_all(directory)?;
    let path = writer_file(directory, package, writer);
    let lock = File::create(&path)?;
    lock.lock()?;
    Ok(Writer { _lock: lock, path })
}

/// Whether a writer other than `own` is writing the package's bundle; removes the files of writers that died.
fn others_writing(directory: &Path, package: &Path, own: &str) -> bool {
    let (prefix, own) = (format!("{}.", name(package)), writer_file(directory, package, own));
    let Ok(entries) = std::fs::read_dir(directory) else {
        return false;
    };
    let mut writing = false;
    for path in entries.filter_map(Result::ok).map(|entry| entry.path()) {
        let theirs = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with(&prefix) && name.ends_with(&format!(".{WRITER_EXTENSION}")));
        if !theirs || path == own {
            continue;
        }
        match File::open(&path).map(|file| file.try_lock()) {
            Ok(Ok(())) => {
                let _ = std::fs::remove_file(&path);
            }
            Ok(Err(TryLockError::WouldBlock)) => writing = true,
            // Can't tell: count it, so nothing is published from what it may have written.
            Ok(Err(TryLockError::Error(_))) => writing = true,
            Err(_) => {}
        }
    }
    writing
}

fn load(path: &Path, package: &Path) -> Option<Value> {
    let record: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    let current = record["version"] == RECORD_VERSION && record["package"] == package.to_string_lossy().as_ref();
    current.then_some(record)
}

fn store(path: &Path, record: &Value) -> std::io::Result<()> {
    let staging = path.with_extension(format!("{}-{}.tmp", std::process::id(), SEQUENCE.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&staging, record.to_string())?;
    std::fs::rename(&staging, path)
}

/// Runs `change` on the package's record file while holding its lock.
fn locked<T>(directory: &Path, package: &Path, change: impl FnOnce(&Path) -> std::io::Result<T>) -> std::io::Result<T> {
    std::fs::create_dir_all(directory)?;
    let path = file(directory, package);
    let lock = File::create(path.with_extension("lock"))?;
    lock.lock()?;
    change(&path)
}

/// The package's record, if it has one.
pub(super) fn read(directory: &Path, package: &Path) -> Option<Record> {
    let record = load(&file(directory, package), package)?;
    match (record["sources"].as_str(), record["bundle"].as_str()) {
        (Some(sources), Some(bundle)) => Some(Record::Built {
            sources: sources.to_owned(),
            bundle: bundle.to_owned(),
        }),
        _ => Some(Record::Unfinished),
    }
}

/// Marks the package's record unfinished, owned by a new run of `writer`: returns the run's claim, for [`publish`].
pub(super) fn claim(directory: &Path, package: &Path, writer: &str) -> std::io::Result<String> {
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    let owner = format!("{}-{nanos}-{}", std::process::id(), SEQUENCE.fetch_add(1, Ordering::Relaxed));
    locked(directory, package, |path| {
        let overlapped = others_writing(directory, package, writer);
        store(
            path,
            &json!({"version": RECORD_VERSION, "package": package.to_string_lossy(), "owner": owner, "overlapped": overlapped}),
        )
    })?;
    Ok(owner)
}

/// Saves the digests of the sources a run built from and the bundle it left, if the run's claim still owns the record
/// (a later run's claim supersedes it) and no other writer was writing when it claimed. Says whether it saved.
pub(super) fn publish(directory: &Path, package: &Path, owner: &str, sources: &str, bundle: &str) -> std::io::Result<bool> {
    locked(directory, package, |path| {
        if load(path, package).is_none_or(|record| record["owner"] != owner || record["overlapped"] != false) {
            return Ok(false);
        }
        let record =
            json!({"version": RECORD_VERSION, "package": package.to_string_lossy(), "owner": owner, "sources": sources, "bundle": bundle});
        store(path, &record).map(|()| true)
    })
}
