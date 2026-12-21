//! Removing what a run lent: each `node_modules` (or `@scope`) directory it made, and each link it added to a
//! `node_modules` the commit tracks files in, only once it is established that it is the one lending made, reached from
//! the copy's root through real directories alone, so removing it never follows a link into the working tree; and the
//! record a leased workspace keeps of them meanwhile. Removing a directory never goes past another file system mounted
//! in it ([`remove_entry`]).

use std::{
    fs, io,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};

use super::mounts::{mounted, mounted_on_the_way, repository_in};
use serde_json::{Value, json};

/// Which file system object something is, not following a link: its device and inode on Unix, its volume serial number
/// and file index (the NTFS file ID) on Windows.
pub(super) type Identity = (u64, u64);

/// A `node_modules` directory lending made at `directory`, in the copy at `root`, with both their identities when
/// they were made (`None` before it was).
#[derive(Clone)]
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
            root_identity: identity(root),
            identity: None,
        }
    }

    /// Notes the identity of the directory, once made.
    pub(super) fn made(&mut self) {
        self.identity = identity(&self.directory);
    }

    /// What is at its path now.
    fn found(&self) -> Found {
        reached(&self.root, self.root_identity, &self.directory, self.identity)
    }

    /// Removes it, and the links in it, never what they point to. Whether it is gone: removed, or never made. One
    /// whose ownership can't be established is left alone.
    pub(super) fn remove(&self) -> bool {
        match self.found() {
            Found::Gone => true,
            // Removing a directory removes the links in it, not their targets.
            Found::Made => {
                mounted_on_the_way(&self.root, &self.directory).is_none() && remove_entry(&self.directory, device(&self.root)).is_ok()
            }
            Found::Unknown => false,
        }
    }
}

/// A link lending added at `link` to a `node_modules` the commit tracks files in (or to one of its `@scope`
/// directories), in the copy at `root`, pointing to `target`, with the identities of the root and of the directory
/// holding it when it was made.
#[derive(Clone)]
pub(super) struct Linked {
    pub(super) root: PathBuf,
    pub(super) link: PathBuf,
    pub(super) target: PathBuf,
    root_identity: Option<Identity>,
    parent_identity: Option<Identity>,
}

impl Linked {
    /// The link `link` to `target`, about to be made in a directory of the copy at `root`.
    pub(super) fn planned(root: &Path, link: PathBuf, target: PathBuf) -> Self {
        let parent_identity = link.parent().and_then(identity);
        Self {
            root: root.to_path_buf(),
            link,
            target,
            root_identity: identity(root),
            parent_identity,
        }
    }

    /// What is at its path now: the link lending made only when the directory holding it is the one it was made in,
    /// reached through the copy's real directories, and it is still a link to the same target.
    fn found(&self) -> Found {
        let Some(parent) = self.link.parent() else {
            return Found::Unknown;
        };
        match reached(&self.root, self.root_identity, parent, self.parent_identity) {
            Found::Made => {}
            other => return other,
        }
        match fs::symlink_metadata(&self.link) {
            Err(error) if error.kind() == ErrorKind::NotFound => Found::Gone,
            Ok(metadata) if metadata.is_symlink() && fs::read_link(&self.link).is_ok_and(|target| same_target(&target, &self.target)) => {
                Found::Made
            }
            _ => Found::Unknown,
        }
    }

    /// Removes the link itself, never what it points to. Whether it is gone: removed, or never made. One whose
    /// ownership can't be established is left alone, and so is everything else in the directory holding it.
    pub(super) fn remove(&self) -> bool {
        match self.found() {
            Found::Gone => true,
            Found::Made => mounted_on_the_way(&self.root, &self.link).is_none() && remove_link(&self.link).is_ok(),
            Found::Unknown => false,
        }
    }
}

/// Whether a link's target `read` back is `made`, the one it was made with: on Windows, a verbatim path (`\\?\C:\…`,
/// what canonicalizing gives) may read back without its prefix, or with the NT one (`\??\`), and a `/` as a `\`.
fn same_target(read: &Path, made: &Path) -> bool {
    #[cfg(windows)]
    {
        let plain = |path: &Path| {
            let text = path.to_string_lossy();
            // Only the prefix: NTFS directories can be case-sensitive, so `Package` and `package` may differ.
            text.strip_prefix(r"\\?\")
                .or_else(|| text.strip_prefix(r"\??\"))
                .unwrap_or(&text)
                .replace('/', r"\")
        };
        plain(read) == plain(made)
    }
    #[cfg(not(windows))]
    {
        read == made
    }
}

/// What is at `path` in the copy at `root` (whose identity was `root_identity`): the directory whose identity was
/// `expected`, reached through the copy's real directories; nothing; or something whose ownership can't be
/// established, a link on the way or another directory.
fn reached(root: &Path, root_identity: Option<Identity>, path: &Path, expected: Option<Identity>) -> Found {
    // Only a root that is gone is gone: one that can't be read (permissions, an I/O error) may still hold it.
    let metadata = match fs::symlink_metadata(root) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Found::Gone,
        Err(_) => return Found::Unknown,
    };
    if !real_directory(&metadata) || root_identity.is_none() || identity(root) != root_identity {
        return Found::Unknown;
    }
    let Ok(relative) = path.strip_prefix(root) else {
        return Found::Unknown;
    };
    let mut at = root.to_path_buf();
    let components: Vec<_> = relative.components().collect();
    for (index, component) in components.iter().enumerate() {
        at.push(component);
        let metadata = match fs::symlink_metadata(&at) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == ErrorKind::NotFound => return Found::Gone,
            Err(_) => return Found::Unknown,
        };
        let last = index + 1 == components.len();
        if !real_directory(&metadata) || (last && (expected.is_none() || identity(&at) != expected)) {
            return Found::Unknown;
        }
    }
    if components.is_empty() && (expected.is_none() || identity(&at) != expected) {
        return Found::Unknown;
    }
    Found::Made
}

/// Whether `metadata` is a directory's, not a link's.
fn real_directory(metadata: &fs::Metadata) -> bool {
    metadata.is_dir() && !metadata.is_symlink()
}

/// What `path` is ([`Identity`]), not following a link; `None` when it can't be read.
#[cfg(unix)]
pub(super) fn identity(path: &Path) -> Option<Identity> {
    use std::os::unix::fs::MetadataExt;
    let metadata = fs::symlink_metadata(path).ok()?;
    Some((metadata.dev(), metadata.ino()))
}

/// What `path` is ([`Identity`]), not following a link or junction: read from a handle to it, as std's
/// `MetadataExt::volume_serial_number` and `file_index` are unstable. A creation time wouldn't do: NTFS tunnels it,
/// giving a directory made where another was just removed the old one's.
#[cfg(windows)]
pub(super) fn identity(path: &Path) -> Option<Identity> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, GetFileInformationByHandle,
    };

    // No access rights are needed to read its information; backup semantics open a directory, and the reparse point
    // flag opens a link or junction itself.
    let file = fs::OpenOptions::new()
        .access_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .ok()?;
    let mut information: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: the handle is open for the call and `information` is a valid, writable BY_HANDLE_FILE_INFORMATION.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut information) } == 0 {
        return None;
    }
    let index = (u64::from(information.nFileIndexHigh) << 32) | u64::from(information.nFileIndexLow);
    Some((u64::from(information.dwVolumeSerialNumber), index))
}

#[cfg(not(any(unix, windows)))]
pub(super) fn identity(_path: &Path) -> Option<Identity> {
    None
}

/// The file system (device) `path` is on, not following a link.
pub(super) fn device(path: &Path) -> Option<u64> {
    identity(path).map(|(device, _)| device)
}

/// Removes what is at `path`: a link or file itself, a directory with what it holds, never what a link in it points to
/// (std's `remove_dir_all` doesn't follow links) and never past another file system mounted in it, a bind mount that
/// looks like a real directory: a directory on another device than `device` (the workspace's) fails it before anything
/// is removed. On Windows a mounted volume is a reparse point, which is removed as the link it is.
pub(super) fn remove_entry(path: &Path, device: Option<u64>) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if !real_directory(&metadata) {
        return remove_link(path);
    }
    if let Some(mounted) = mounted(path, device)? {
        return Err(io::Error::other(format!(
            "{} is another file system mounted in the workspace, which isn't removed",
            mounted.display()
        )));
    }
    if let Some(repository) = repository_in(path)? {
        return Err(io::Error::other(format!(
            "{} is another repository's checkout, which isn't removed",
            repository.display()
        )));
    }
    fs::remove_dir_all(path)
}

/// Removes the link or file at `path` itself, never its target: Windows removes a link to a directory (or a junction)
/// as a directory. A failure is the first attempt's.
pub(super) fn remove_link(path: &Path) -> io::Result<()> {
    fs::remove_file(path).or_else(|error| fs::remove_dir(path).map_err(|_| error))
}

/// What lending made in a copy, removed when the run ends: a directory, with the links in it, or a link it added to a
/// directory the commit tracks files in.
pub(super) enum Lending {
    Directory(Made),
    Link(Linked),
}

impl Lending {
    /// Removes it ([`Made::remove`], [`Linked::remove`]). Whether it is gone.
    pub(super) fn remove(&self) -> bool {
        match self {
            Self::Directory(made) => made.remove(),
            Self::Link(linked) => linked.remove(),
        }
    }

    /// Where it is.
    pub(super) fn path(&self) -> &Path {
        match self {
            Self::Directory(made) => &made.directory,
            Self::Link(linked) => &linked.link,
        }
    }

    /// As its record holds it.
    fn json(&self) -> Value {
        let pair = |identity: Option<Identity>| identity.map(|(a, b)| [a, b]);
        match self {
            Self::Directory(made) => json!({"root": made.root, "directory": made.directory,
                "rootIdentity": pair(made.root_identity), "identity": pair(made.identity)}),
            Self::Link(linked) => json!({"root": linked.root, "link": linked.link, "target": linked.target,
                "rootIdentity": pair(linked.root_identity), "parentIdentity": pair(linked.parent_identity)}),
        }
    }

    /// One read from its record; `None` when it can't be.
    fn from_json(entry: &Value) -> Option<Self> {
        let pair = |value: &Value| Some((value[0].as_u64()?, value[1].as_u64()?));
        let root = PathBuf::from(entry["root"].as_str()?);
        if let Some(link) = entry["link"].as_str() {
            return Some(Self::Link(Linked {
                root,
                link: PathBuf::from(link),
                target: PathBuf::from(entry["target"].as_str()?),
                root_identity: pair(&entry["rootIdentity"]),
                parent_identity: pair(&entry["parentIdentity"]),
            }));
        }
        Some(Self::Directory(Made {
            root,
            directory: PathBuf::from(entry["directory"].as_str()?),
            root_identity: pair(&entry["rootIdentity"]),
            identity: pair(&entry["identity"]),
        }))
    }
}

/// Removes what is recorded at `record` that a run lent a leased workspace and didn't remove (the `node_modules`
/// directories it made, and the links it added beside a commit's tracked files), then the record. When one can't be
/// removed, or isn't established as the one lending made (or the record can't be read), it stays recorded and this
/// fails: nothing may check out, install or prepare there while links into the working tree's packages may remain.
pub(crate) fn reclaim(record: &Path) -> Result<()> {
    let bytes = match fs::read(record) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error).with_context(|| unresolved(record, "its record of them can't be read")),
    };
    let listed: Vec<Value> = serde_json::from_slice(&bytes).with_context(|| unresolved(record, "its record of them can't be read"))?;
    let mut lent = Vec::new();
    for entry in &listed {
        let Some(lending) = Lending::from_json(entry) else {
            bail!(unresolved(record, "its record of them can't be read"));
        };
        lent.push(lending);
    }
    let remaining: Vec<&Lending> = lent.iter().filter(|lending| !lending.remove()).collect();
    if remaining.is_empty() {
        return match fs::remove_file(record) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error.into()),
            _ => Ok(()),
        };
    }
    write_record(record, &remaining)?;
    let named: Vec<String> = remaining.iter().map(|lending| lending.path().display().to_string()).collect();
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

/// Writes the record of `lent`, whole or not at all.
pub(super) fn write_record(record: &Path, lent: &[&Lending]) -> Result<()> {
    let listed: Vec<Value> = lent.iter().map(|lending| lending.json()).collect();
    let partial = record.with_extension("json.partial");
    fs::write(&partial, serde_json::to_vec(&listed)?)?;
    fs::rename(&partial, record)?;
    Ok(())
}
