//! The inputs of a renderer's last successful build, saved in the per-user cache so a view that shows its projection
//! again, in this service or a later one, knows whether its bundle was built from the sources as they are. A record
//! names the renderer package's absolute path and the digest of a complete scan of its sources; it is written
//! atomically, and anything unreadable or in another format is no record at all.

use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::constants::{RECORD_NAME_LENGTH, RECORD_VERSION};

fn file(directory: &Path, package: &Path) -> PathBuf {
    let digest = format!("{:x}", Sha256::digest(package.as_os_str().as_encoded_bytes()));
    directory.join(format!("{}.json", &digest[..RECORD_NAME_LENGTH]))
}

/// The digest of the sources the package's last successful build read, if one was saved.
pub(super) fn read(directory: &Path, package: &Path) -> Option<String> {
    let record: Value = serde_json::from_slice(&std::fs::read(file(directory, package)).ok()?).ok()?;
    let current = record["version"] == RECORD_VERSION && record["package"] == package.to_string_lossy().as_ref();
    current.then(|| record["digest"].as_str().map(str::to_owned)).flatten()
}

/// Forgets the package's record, as a build starts writing its bundle.
pub(super) fn remove(directory: &Path, package: &Path) {
    let _ = std::fs::remove_file(file(directory, package));
}

/// Saves the digest of the sources the package's build read.
pub(super) fn write(directory: &Path, package: &Path, digest: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(directory)?;
    let record = json!({"version": RECORD_VERSION, "package": package.to_string_lossy(), "digest": digest});
    let path = file(directory, package);
    // Its own staging file, so two writers (two services, or two builds' ends) never write into one.
    static WRITES: AtomicU64 = AtomicU64::new(0);
    let staging = path.with_extension(format!("{}-{}.tmp", std::process::id(), WRITES.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&staging, record.to_string())?;
    std::fs::rename(&staging, &path)
}
