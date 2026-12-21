//! Telling another file system mounted in the workspace apart from its own directories, so removal never goes past
//! one: by device, and on Linux, where a bind mount of the same file system keeps its device, by the mount points the
//! system lists. Nor does it go past another repository checked out inside what it removes.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use super::cleanup::device;

/// The first directory in or at `path` (a real directory) that is another file system mounted there: on another device
/// than `device`, not following links, or (on Linux, where a bind mount of the same file system keeps its device) a
/// mount point the system lists.
#[cfg(unix)]
pub(super) fn mounted(path: &Path, device: Option<u64>) -> io::Result<Option<PathBuf>> {
    let Some(device) = device else {
        return Ok(Some(path.to_path_buf()));
    };
    let canonical = fs::canonicalize(path)?;
    if let Some(point) = point_within(mount_points()?, &canonical) {
        return Ok(Some(point));
    }
    let mut pending = vec![path.to_path_buf()];
    while let Some(directory) = pending.pop() {
        if self::device(&directory) != Some(device) {
            return Ok(Some(directory));
        }
        for entry in fs::read_dir(&directory)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                pending.push(entry.path());
            }
        }
    }
    Ok(None)
}

/// The first directory in or at `path` (a real directory) holding a `.git`, file or directory: another repository
/// checked out there (a package cloned into place, a nested checkout), whose work isn't the workspace's to remove.
/// Found without following links.
pub(super) fn repository_in(path: &Path) -> io::Result<Option<PathBuf>> {
    let mut pending = vec![path.to_path_buf()];
    while let Some(directory) = pending.pop() {
        if fs::symlink_metadata(directory.join(".git")).is_ok() {
            return Ok(Some(directory));
        }
        for entry in fs::read_dir(&directory)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                pending.push(entry.path());
            }
        }
    }
    Ok(None)
}

/// A mount point between the workspace at `root` and `path` in it, exclusive of both: what is at `path` is then another
/// file system's, which isn't the workspace's to remove. By device, and on Linux by the mount points it lists.
pub(super) fn mounted_on_the_way(root: &Path, path: &Path) -> Option<PathBuf> {
    let device = device(root);
    let relative = path.strip_prefix(root).ok()?;
    let mut at = root.to_path_buf();
    let mut components: Vec<_> = relative.components().collect();
    components.pop();
    for component in components {
        at.push(component);
        if self::device(&at) != device {
            return Some(at);
        }
    }
    // What can't be resolved, or a system whose mount points can't be read, counts as mounted: nothing is removed.
    let (Ok(root), Ok(parent), Ok(points)) = (fs::canonicalize(root), fs::canonicalize(path.parent()?), mount_points()) else {
        return Some(path.to_path_buf());
    };
    let path = parent;
    points
        .into_iter()
        .find(|point| point != &root && point.starts_with(&root) && path.starts_with(point))
}

/// Whether `directory` in the workspace at `root`, or a directory on the way to it, is another file system mounted
/// there: the way to anything in it passes the mount.
pub(super) fn mounted_at(root: &Path, directory: &Path) -> bool {
    mounted_on_the_way(root, &directory.join("node_modules")).is_some()
}

/// Where file systems are mounted, as the system lists them: on Linux, `/proc/self/mountinfo`'s mount points. A bind
/// mount there keeps the device of the file system it shows, so its device alone doesn't tell it apart. Elsewhere
/// none are listed, and the device does.
/// When they can't be read, this fails, and nothing is removed: a bind mount can't be told apart without them.
#[cfg(target_os = "linux")]
pub(super) fn mount_points() -> io::Result<Vec<PathBuf>> {
    Ok(listed_points(&fs::read("/proc/self/mountinfo")?))
}

/// The mount points `/proc/self/mountinfo`'s text `listed` names: each line's fifth field, unescaped.
#[cfg(any(target_os = "linux", all(test, unix)))]
pub(super) fn listed_points(listed: &[u8]) -> Vec<PathBuf> {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};
    listed
        .split(|byte| *byte == b'\n')
        .filter_map(|line| line.split(|byte| *byte == b' ').nth(4))
        .map(|point| PathBuf::from(OsString::from_vec(unescaped(point))))
        .collect()
}

/// The first of `points` at or below `path`, matched component by component: `/work/repo` doesn't hold `/work/repo2`.
#[cfg(unix)]
pub(super) fn point_within(points: Vec<PathBuf>, path: &Path) -> Option<PathBuf> {
    points.into_iter().find(|point| point.starts_with(path))
}

#[cfg(not(target_os = "linux"))]
pub(super) fn mount_points() -> io::Result<Vec<PathBuf>> {
    Ok(Vec::new())
}

/// A mount point as `/proc/self/mountinfo` writes it, its spaces, tabs, newlines and backslashes as octal escapes
/// (`\040`), read back as the bytes of its path.
#[cfg(any(target_os = "linux", all(test, unix)))]
pub(super) fn unescaped(bytes: &[u8]) -> Vec<u8> {
    let mut read = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let octal = bytes
            .get(index + 1..index + 4)
            .filter(|digits| digits.iter().all(|digit| (b'0'..=b'7').contains(digit)));
        match (bytes[index], octal) {
            (b'\\', Some(digits)) => {
                read.push(
                    digits
                        .iter()
                        .fold(0u8, |value, digit| value.wrapping_mul(8).wrapping_add(digit - b'0')),
                );
                index += 4;
            }
            (byte, _) => {
                read.push(byte);
                index += 1;
            }
        }
    }
    read
}

/// On Windows another volume is mounted at a reparse point, which is never a real directory.
#[cfg(not(unix))]
pub(super) fn mounted(_path: &Path, _device: Option<u64>) -> io::Result<Option<PathBuf>> {
    Ok(None)
}
