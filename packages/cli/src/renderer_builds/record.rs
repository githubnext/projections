//! The inputs of a renderer's last successful build, saved in the per-user cache so a view that shows its projection
//! again, in this service or a later one, knows whether its bundle was built from the sources as they are.
//!
//! A run that starts writing a bundle first claims the package's record: the record becomes unfinished, owned by that
//! run. Only the run that still owns it publishes the digest of the sources it built from, and of the bundle as it
//! left it, once it succeeds, so a failed, interrupted or superseded run leaves it unfinished, and a bundle with an
//! unfinished record is never current. Nor is a bundle that differs from the one published: whatever wrote it since
//! (a build whose claim couldn't be saved, another service's older build), it isn't what those sources built.
//! Claims and publications for one package are serialized by a lock file, across services too. A record names the
//! renderer package's absolute path and is written atomically; anything unreadable or in another format is no record.

use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::SystemTime,
};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::constants::{RECORD_NAME_LENGTH, RECORD_VERSION};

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

fn file(directory: &Path, package: &Path) -> PathBuf {
    let digest = format!("{:x}", Sha256::digest(package.as_os_str().as_encoded_bytes()));
    directory.join(format!("{}.json", &digest[..RECORD_NAME_LENGTH]))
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

/// Marks the package's record unfinished, owned by a new run: returns the run's claim, for [`publish`].
pub(super) fn claim(directory: &Path, package: &Path) -> std::io::Result<String> {
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    let owner = format!("{}-{nanos}-{}", std::process::id(), SEQUENCE.fetch_add(1, Ordering::Relaxed));
    locked(directory, package, |path| {
        store(
            path,
            &json!({"version": RECORD_VERSION, "package": package.to_string_lossy(), "owner": owner}),
        )
    })?;
    Ok(owner)
}

/// Saves the digests of the sources a run built from and the bundle it left, if the run's claim still owns the record:
/// a later run's claim supersedes it. Says whether it saved.
pub(super) fn publish(directory: &Path, package: &Path, owner: &str, sources: &str, bundle: &str) -> std::io::Result<bool> {
    locked(directory, package, |path| {
        if load(path, package).is_none_or(|record| record["owner"] != owner) {
            return Ok(false);
        }
        let record =
            json!({"version": RECORD_VERSION, "package": package.to_string_lossy(), "owner": owner, "sources": sources, "bundle": bundle});
        store(path, &record).map(|()| true)
    })
}
