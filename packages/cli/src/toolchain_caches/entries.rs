//! What a trim removes as one entry of a toolchain cache, by its [`Layout`].

use super::{Kind, Layout};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::SystemTime,
};

/// What a trim removes as one: a file of the build cache, or a module version.
#[derive(Debug)]
pub(super) struct Entry {
    /// Its files and directories, the first naming it; removed in this order.
    pub(super) paths: Vec<PathBuf>,
    pub(super) bytes: u64,
    /// When it was last used, as far as the cache tells.
    pub(super) used: SystemTime,
}

/// The entries a trim of the `kind` cache at `path` may remove ([`Layout`]).
pub(super) fn entries(kind: &Kind, path: &Path) -> Vec<Entry> {
    match kind.layout {
        Layout::Files => files(path),
        Layout::Modules => modules(path),
        Layout::Directories => directories(path),
    }
}

/// Each directory in the cache's own, with its marker ([`super::marker`]), last used when it was last marked; what a
/// trim was removing when it was stopped ([`remove`]) and markers left without their directory go first.
fn directories(path: &Path) -> Vec<Entry> {
    let mut found = abandoned(path);
    for entry in fs::read_dir(path).into_iter().flatten().flatten() {
        let directory = entry.path();
        let Ok(metadata) = fs::symlink_metadata(&directory) else { continue };
        if directory == evicting(&Layout::Directories, path) {
            continue;
        }
        if !metadata.is_dir() {
            let marker = directory.extension().is_some_and(|extension| extension == "used");
            if marker && fs::symlink_metadata(directory.with_extension("")).is_err() {
                found.push(Entry {
                    bytes: metadata.len(),
                    used: SystemTime::UNIX_EPOCH,
                    paths: vec![directory],
                });
            }
            continue;
        }
        let marker = super::marker(&directory);
        let used = fs::symlink_metadata(&marker).map_or_else(|_| modified(&metadata), |marked| modified(&marked));
        found.push(Entry {
            bytes: tree_size(&directory),
            used,
            paths: vec![directory, marker],
        });
    }
    found
}

/// Every file in a directory below the cache's own, where a toolchain keeps its
/// entries (Go: `00/` to `ff/`). Files in the cache's own directory (Go's
/// `README` and `trim.txt`) are kept.
fn files(path: &Path) -> Vec<Entry> {
    let mut found = Vec::new();
    let mut pending: Vec<(PathBuf, usize)> = vec![(path.to_path_buf(), 0)];
    while let Some((directory, depth)) = pending.pop() {
        for entry in fs::read_dir(&directory).into_iter().flatten().flatten() {
            let Ok(metadata) = entry.metadata() else { continue };
            if metadata.is_dir() {
                pending.push((entry.path(), depth + 1));
            } else if metadata.is_file() && depth > 0 {
                found.push(Entry {
                    paths: vec![entry.path()],
                    bytes: metadata.len(),
                    used: modified(&metadata),
                });
            }
        }
    }
    found
}

/// Go's module cache at `root`: each module version (its extracted directory, then its download's `.zip` and
/// `.ziphash`, so an interrupted trim leaves a download Go extracts again) and each version control checkout.
fn modules(root: &Path) -> Vec<Entry> {
    let mut found = Vec::new();
    let mut extracted = BTreeMap::new();
    // An extracted module version is the first directory on its path whose name holds `@`, which module paths never do.
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory).into_iter().flatten().flatten() {
            let path = entry.path();
            let Ok(metadata) = fs::symlink_metadata(&path) else { continue };
            if !metadata.is_dir() || (directory == root && entry.file_name() == "cache") {
                continue;
            }
            if entry.file_name().to_string_lossy().contains('@') {
                extracted.insert(path.clone(), found.len());
                found.push(Entry {
                    bytes: tree_size(&path),
                    used: modified(&metadata),
                    paths: vec![path],
                });
            } else {
                pending.push(path);
            }
        }
    }
    // Downloads: `cache/download/<module>/@v/<version>.zip` and `.ziphash`, with their extracted directory, or alone,
    // and abandoned ones.
    let downloads = root.join("cache").join("download");
    let mut pending = vec![downloads.clone()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory).into_iter().flatten().flatten() {
            let path = entry.path();
            if fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.is_dir()) {
                pending.push(path);
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            // What Go was writing when it was killed (`<version>.zip<random>.tmp`), removed only when it fetches that
            // version again, what the Go extractors were copying in from the user's module cache, and the checksum
            // database's records and tiles (`sumdb/`), each fetched again when Go needs it.
            let checksums = path.starts_with(downloads.join("sumdb"));
            if checksums || name.ends_with(".projections-copy") || (name.ends_with(".tmp") && directory.ends_with("@v")) {
                found.push(Entry {
                    bytes: tree_size(&path),
                    used: fs::symlink_metadata(&path).map_or(SystemTime::UNIX_EPOCH, |metadata| modified(&metadata)),
                    paths: vec![path],
                });
                continue;
            }
            let Some(module) = directory
                .file_name()
                .filter(|name| *name == "@v")
                .and_then(|_| directory.parent()?.strip_prefix(&downloads).ok())
            else {
                continue;
            };
            let Some(version) = name.strip_suffix(".zip") else { continue };
            let files: Vec<PathBuf> = [path.clone(), directory.join(format!("{version}.ziphash"))]
                .into_iter()
                .filter(|file| file.is_file())
                .collect();
            let bytes = files.iter().map(|file| tree_size(file)).sum();
            let directory = root.join(format!("{}@{version}", module.display()));
            match extracted.get(&directory) {
                Some(&index) => {
                    found[index].bytes += bytes;
                    found[index].paths.extend(files);
                }
                None => found.push(Entry {
                    used: fs::symlink_metadata(&path).map_or(SystemTime::UNIX_EPOCH, |metadata| modified(&metadata)),
                    bytes,
                    paths: files,
                }),
            }
        }
    }
    // Version control checkouts Go fetches modules from directly (`GOPRIVATE`, `direct`), with their `.info`.
    for entry in fs::read_dir(root.join("cache").join("vcs")).into_iter().flatten().flatten() {
        let path = entry.path();
        let Ok(metadata) = fs::symlink_metadata(&path) else { continue };
        if metadata.is_dir() {
            let info = path.with_extension("info");
            found.push(Entry {
                bytes: tree_size(&path) + tree_size(&info),
                used: modified(&metadata),
                paths: vec![path, info],
            });
        }
    }
    found.extend(abandoned_in(&evicting(&Layout::Modules, root)));
    found
}

/// What a trim of the keyed directories at `root` was removing when it was stopped ([`remove`]), removed first.
fn abandoned(root: &Path) -> Vec<Entry> {
    abandoned_in(&evicting(&Layout::Directories, root))
}

/// Each directory in `evicting`, least recently used of all.
fn abandoned_in(evicting: &Path) -> Vec<Entry> {
    fs::read_dir(evicting)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| Entry {
            bytes: tree_size(&entry.path()),
            used: SystemTime::UNIX_EPOCH,
            paths: vec![entry.path()],
        })
        .collect()
}

/// Where a cache at `root` moves directories to remove them, out of sight of what uses it: Go's module cache under its
/// own `cache/`, keyed directories in `.evicting`, which no key is named.
fn evicting(layout: &Layout, root: &Path) -> PathBuf {
    match layout {
        Layout::Directories => root.join(".evicting"),
        _ => root.join("cache").join("evicting"),
    }
}

/// The size in bytes of the files at or below `path`, links never followed.
fn tree_size(path: &Path) -> u64 {
    let Ok(metadata) = fs::symlink_metadata(path) else { return 0 };
    if !metadata.is_dir() {
        return if metadata.is_file() { metadata.len() } else { 0 };
    }
    fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| tree_size(&entry.path()))
        .sum()
}

fn modified(metadata: &fs::Metadata) -> SystemTime {
    metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH)
}

/// Removes `entry`'s files and directories, in order, from the `kind` cache at `root`. A module cache's directory, and a
/// keyed directory, is first moved out of where it's used, whole ([`evict`]), so a trim stopped halfway never leaves Go
/// a module version, or an extractor its cache, missing files it would take as complete; its read-only directories are
/// then made writable, as `go clean -modcache` does. A build cache's never are.
pub(super) fn remove(kind: &Kind, root: &Path, entry: &Entry) -> std::io::Result<()> {
    for path in &entry.paths {
        let Ok(metadata) = fs::symlink_metadata(path) else { continue };
        if !metadata.is_dir() {
            fs::remove_file(path)?;
        } else if kind.layout != Layout::Files {
            // Moved whole out of where it's used first, so a trim stopped halfway never leaves an extraction a
            // directory missing files; what a toolchain or an extractor left read-only is removed too.
            let evicted = evict(&kind.layout, root, path)?;
            crate::runtime::remove_tree(&evicted);
            if fs::symlink_metadata(&evicted).is_ok() {
                return Err(std::io::Error::other("its directory could not be removed"));
            }
        } else {
            fs::remove_dir_all(path)?;
        }
    }
    Ok(())
}

/// Moves the directory `path` of the cache at `root` into its [`evicting`] directory under a name of its own, in one
/// rename, unless it is there already, and returns where it is. Its own permissions first let it move, which a
/// read-only directory's don't on Linux.
fn evict(layout: &Layout, root: &Path, path: &Path) -> std::io::Result<PathBuf> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let evicting = evicting(layout, root);
    if path.parent() == Some(evicting.as_path()) {
        return Ok(path.to_path_buf());
    }
    fs::create_dir_all(&evicting)?;
    let mut permissions = fs::symlink_metadata(path)?.permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        permissions.set_mode(permissions.mode() | 0o700);
    }
    #[cfg(not(unix))]
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    fs::set_permissions(path, permissions)?;
    let evicted = evicting.join(format!("{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    fs::rename(path, &evicted)?;
    Ok(evicted)
}
