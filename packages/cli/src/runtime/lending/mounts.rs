//! Telling another file system mounted in the workspace apart from its own directories, so removal never goes past
//! one: by device, and on Linux, where a bind mount of the same file system keeps its device, by the mount points the
//! system lists.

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
    if let Ok(canonical) = fs::canonicalize(path)
        && let Some(point) = mount_points().into_iter().find(|point| point.starts_with(&canonical))
    {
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
    let (root, path) = (fs::canonicalize(root).ok()?, fs::canonicalize(path.parent()?).ok()?);
    mount_points()
        .into_iter()
        .find(|point| point != &root && point.starts_with(&root) && path.starts_with(point))
}

/// Where file systems are mounted, as the system lists them: on Linux, `/proc/self/mountinfo`'s mount points. A bind
/// mount there keeps the device of the file system it shows, so its device alone doesn't tell it apart. Elsewhere
/// none are listed, and the device does.
#[cfg(target_os = "linux")]
pub(super) fn mount_points() -> Vec<PathBuf> {
    let Ok(listed) = fs::read_to_string("/proc/self/mountinfo") else {
        return Vec::new();
    };
    listed
        .lines()
        .filter_map(|line| line.split(' ').nth(4))
        .map(|point| PathBuf::from(unescaped(point)))
        .collect()
}

#[cfg(not(target_os = "linux"))]
pub(super) fn mount_points() -> Vec<PathBuf> {
    Vec::new()
}

/// A mount point as `/proc/self/mountinfo` writes it, its spaces, tabs, newlines and backslashes as octal escapes
/// (`\040`), read back.
#[cfg(any(target_os = "linux", all(test, unix)))]
pub(super) fn unescaped(written: &str) -> String {
    let bytes = written.as_bytes();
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
    String::from_utf8_lossy(&read).into_owned()
}

/// On Windows another volume is mounted at a reparse point, which is never a real directory.
#[cfg(not(unix))]
pub(super) fn mounted(_path: &Path, _device: Option<u64>) -> io::Result<Option<PathBuf>> {
    Ok(None)
}
