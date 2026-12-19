//! Removing what a run lent: each `node_modules` directory it made, only once it is established that it is the one
//! lending made, reached from the copy's root through real directories alone, so removing it never follows a link
//! into the working tree; and the record a leased workspace keeps of them meanwhile.

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

/// Which file system object a directory is: its device and inode (on Windows, its creation time).
type Identity = (u64, u64);

/// A `node_modules` directory lending made at `directory`, in the copy at `root`, with both their identities when
/// they were made (`None` before it was).
pub(super) struct Made {
    pub(super) root: PathBuf,
    pub(super) directory: PathBuf,
    root_identity: Option<Identity>,
    identity: Option<Identity>,
}

/// What is at a [`Made`]'s path now.
enum Found {
    /// Nothing, reached through the copy's real directories.
    Gone,
    /// The directory lending made, reached through the copy's real directories.
    Made,
    /// Something whose ownership can't be established: a link on the way, or another directory.
    Unknown,
}

impl Made {
    /// The directory `directory` in the copy at `root`, about to be made.
    pub(super) fn planned(root: &Path, directory: PathBuf) -> Self {
        Self {
            root: root.to_path_buf(),
            directory,
            root_identity: fs::symlink_metadata(root).ok().as_ref().and_then(identity),
            identity: None,
        }
    }

    /// Notes the identity of the directory, once made.
    pub(super) fn made(&mut self) {
        self.identity = fs::symlink_metadata(&self.directory).ok().as_ref().and_then(identity);
    }

    /// What is at its path now.
    fn found(&self) -> Found {
        let Ok(root) = fs::symlink_metadata(&self.root) else {
            return Found::Gone;
        };
        if !real_directory(&root) || self.root_identity.is_none() || identity(&root) != self.root_identity {
            return Found::Unknown;
        }
        let Ok(relative) = self.directory.strip_prefix(&self.root) else {
            return Found::Unknown;
        };
        let mut path = self.root.clone();
        let components: Vec<_> = relative.components().collect();
        for (index, component) in components.iter().enumerate() {
            path.push(component);
            let metadata = match fs::symlink_metadata(&path) {
                Ok(metadata) => metadata,
                Err(error) if error.kind() == ErrorKind::NotFound => return Found::Gone,
                Err(_) => return Found::Unknown,
            };
            let last = index + 1 == components.len();
            if !real_directory(&metadata) || (last && (self.identity.is_none() || identity(&metadata) != self.identity)) {
                return Found::Unknown;
            }
        }
        Found::Made
    }

    /// Removes it, and the links in it, never what they point to. Whether it is gone: removed, or never made. One
    /// whose ownership can't be established is left alone.
    pub(super) fn remove(&self) -> bool {
        match self.found() {
            Found::Gone => true,
            // Removing a directory removes the links in it, not their targets.
            Found::Made => fs::remove_dir_all(&self.directory).is_ok(),
            Found::Unknown => false,
        }
    }
}

/// Whether `metadata` is a directory's, not a link's.
fn real_directory(metadata: &fs::Metadata) -> bool {
    metadata.is_dir() && !metadata.is_symlink()
}

#[cfg(unix)]
pub(super) fn identity(metadata: &fs::Metadata) -> Option<Identity> {
    use std::os::unix::fs::MetadataExt;
    Some((metadata.dev(), metadata.ino()))
}

#[cfg(not(unix))]
pub(super) fn identity(metadata: &fs::Metadata) -> Option<Identity> {
    let created = metadata.created().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some((created.as_secs(), u64::from(created.subsec_nanos())))
}

/// Removes the `node_modules` directories recorded at `record` that a run lent a leased workspace and didn't remove,
/// then the record. When one can't be removed, or isn't established as the one lending made (or the record can't be
/// read), it stays recorded and this fails: nothing may check out, install or prepare there while links into the
/// working tree's packages may remain.
pub(crate) fn reclaim(record: &Path) -> Result<()> {
    let bytes = match fs::read(record) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error).with_context(|| unresolved(record, "its record of them can't be read")),
    };
    let listed: Vec<Value> = serde_json::from_slice(&bytes).with_context(|| unresolved(record, "its record of them can't be read"))?;
    let mut made = Vec::new();
    for entry in &listed {
        let (Some(root), Some(directory)) = (entry["root"].as_str(), entry["directory"].as_str()) else {
            bail!(unresolved(record, "its record of them can't be read"));
        };
        let pair = |value: &Value| Some((value[0].as_u64()?, value[1].as_u64()?));
        made.push(Made {
            root: PathBuf::from(root),
            directory: PathBuf::from(directory),
            root_identity: pair(&entry["rootIdentity"]),
            identity: pair(&entry["identity"]),
        });
    }
    let remaining: Vec<&Made> = made.iter().filter(|made| !made.remove()).collect();
    if remaining.is_empty() {
        return match fs::remove_file(record) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        };
    }
    write_record(record, &remaining)?;
    let named: Vec<String> = remaining.iter().map(|made| made.directory.display().to_string()).collect();
    bail!(unresolved(
        record,
        &format!("these couldn't be removed, or aren't the ones it made: {}", named.join(", "))
    ))
}

/// Why a leased workspace can't be used: links into the working tree's packages may remain in it.
fn unresolved(record: &Path, why: &str) -> String {
    format!(
        "A workspace may still hold links into the working tree's node_modules that an earlier run lent it ({why}; recorded in {}), so nothing runs there until they're gone. Run `projections workspace clean`, which removes the workspace without following them",
        record.display()
    )
}

/// Writes the record of `made`, whole or not at all.
pub(super) fn write_record(record: &Path, made: &[&Made]) -> Result<()> {
    let listed: Vec<Value> = made
        .iter()
        .map(|made| {
            json!({"root": made.root, "directory": made.directory,
                "rootIdentity": made.root_identity.map(|(a, b)| [a, b]), "identity": made.identity.map(|(a, b)| [a, b])})
        })
        .collect();
    let partial = record.with_extension("json.partial");
    fs::write(&partial, serde_json::to_vec(&listed)?)?;
    fs::rename(&partial, record)?;
    Ok(())
}
