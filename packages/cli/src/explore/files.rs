//! Reading the repository's files during discovery, which runs on projects nobody has vetted: a read never opens
//! anything but a regular file (a FIFO or device would block), never follows a symbolic link, and holds a bounded
//! number of bytes. Each check is made on the opened handle, not on a path looked up again, so a file swapped for a
//! link or a FIFO after it was matched is still refused.

use std::io::Read;
use std::path::Path;

/// Bytes of a file read at most where its start is enough: a YAML document's top-level keys, or a source's
/// declarations. Every discovery that reads a file's start shares it (Tetragon policies, Go, C# and Elixir sources,
/// Spring settings, Bicep templates), so changing it changes what each of them sees.
const MAX_START: u64 = 256 * 1024;

/// The start of the regular file at `path`, at most [`MAX_START`] bytes, never following a symbolic link: a FIFO or
/// device in the checkout would block discovery.
pub(super) fn read(path: &Path) -> Option<String> {
    start(path, MAX_START)
}

/// The start of the regular file at `path`, at most `max` bytes, never following a symbolic link at its last
/// component: for text matched line by line, where a prefix is enough.
pub(super) fn start(path: &Path, max: u64) -> Option<String> {
    let file = open::file(path)?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(max).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// The whole of the regular `file` (relative to `project`) inside the checkout, or nothing when it or any directory
/// on the way to it is a symbolic link, it is anything but a regular file, its path climbs out of the checkout, or it
/// holds more than `max` bytes: for a document parsed whole, such as JSON, whose start alone wouldn't parse.
pub(super) fn whole(project: &Path, file: &str, max: u64) -> Option<String> {
    let file = projections_extractor_sdk::open_beneath(&project.canonicalize().ok()?, file).ok()?;
    let metadata = file.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > max {
        return None;
    }
    let mut bytes = Vec::new();
    // One byte past the limit tells a file that grew since its metadata was read.
    file.take(max + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > max {
        return None;
    }
    String::from_utf8(bytes).ok()
}

/// The file is opened without following a link at its last component, and without blocking, so a FIFO can't stall
/// discovery. Reads of a path below the checkout go through [`projections_extractor_sdk::open_beneath`], which opens
/// each directory relative to the one before it, refusing a link at every component.
#[cfg(unix)]
mod open {
    use std::fs::File;
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::Path;

    pub(super) fn file(path: &Path) -> Option<File> {
        std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)
            .ok()
    }
}

/// The file is opened as itself rather than what a link or junction names, and refused when it is one.
#[cfg(windows)]
mod open {
    use std::fs::{File, OpenOptions};
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use std::path::Path;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };

    pub(super) fn file(path: &Path) -> Option<File> {
        let file = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
            .open(path)
            .ok()?;
        let metadata = file.metadata().ok()?;
        (metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 && !metadata.is_dir()).then_some(file)
    }
}

#[cfg(not(any(unix, windows)))]
mod open {
    use std::fs::File;
    use std::path::Path;

    pub(super) fn file(_: &Path) -> Option<File> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{start, whole};
    use std::fs;

    const MAX: u64 = 64;

    #[test]
    fn whole_reads_only_bounded_regular_files_inside_the_checkout() {
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("secret.json"), "{}").unwrap();
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("app")).unwrap();
        fs::write(root.path().join("app/package.json"), "{}").unwrap();
        let limit = " ".repeat(MAX as usize);
        fs::write(root.path().join("limit.json"), &limit).unwrap();
        fs::write(root.path().join("large.json"), " ".repeat(MAX as usize + 1)).unwrap();
        assert_eq!(whole(root.path(), "app/package.json", MAX).as_deref(), Some("{}"));
        assert_eq!(whole(root.path(), "./app/package.json", MAX).as_deref(), Some("{}"));
        assert_eq!(whole(root.path(), "limit.json", MAX), Some(limit));
        assert_eq!(whole(root.path(), "large.json", MAX), None);
        assert_eq!(whole(root.path(), "app", MAX), None);
        assert_eq!(whole(root.path(), "", MAX), None);
        assert_eq!(whole(root.path(), "missing.json", MAX), None);
        assert_eq!(whole(root.path(), "../secret.json", MAX), None);
        assert_eq!(whole(root.path(), "app/../app/package.json", MAX), None);
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            symlink(outside.path().join("secret.json"), root.path().join("linked.json")).unwrap();
            symlink(outside.path(), root.path().join("linked")).unwrap();
            symlink(root.path().join("app/package.json"), root.path().join("inner.json")).unwrap();
            symlink(root.path().join("app"), root.path().join("alias")).unwrap();
            assert_eq!(whole(root.path(), "linked.json", MAX), None);
            assert_eq!(whole(root.path(), "linked/secret.json", MAX), None);
            // Even a link that stays inside is skipped: Git records a link, not the file or directory it names.
            assert_eq!(whole(root.path(), "inner.json", MAX), None);
            assert_eq!(whole(root.path(), "alias/package.json", MAX), None);
        }
    }

    #[cfg(unix)]
    #[test]
    fn no_read_blocks_on_or_returns_a_fifo() {
        let root = tempfile::tempdir().unwrap();
        let fifo = root.path().join("pipe.json");
        let path = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
        // SAFETY: `path` is NUL-terminated and outlives the call.
        assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
        // With no writer, opening the FIFO to read would block forever unless it is opened without blocking.
        assert_eq!(whole(root.path(), "pipe.json", MAX), None);
        assert_eq!(start(&fifo, MAX), None);
    }
}
