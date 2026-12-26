//! The walk on Unix: each name opened with `openat` relative to its directory's descriptor, with `O_NOFOLLOW`.

use std::{
    ffi::CString,
    fs::File,
    io,
    os::fd::{AsRawFd, FromRawFd},
    path::Path,
};

use super::Opened;

/// Opens a directory below the root: never a link, never blocking, closed on `exec`.
const DIRECTORY: libc::c_int = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
/// Opens a file: never a link, without blocking (a FIFO would wait for a writer) or becoming the controlling terminal.
const FILE: libc::c_int = libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY | libc::O_CLOEXEC;

/// A directory held open.
pub(super) struct Directory(File);

impl Directory {
    /// The root, opened by its path as the request gives it (following a link it may itself be, as the SDKs do).
    pub(super) fn root(path: &Path) -> io::Result<Self> {
        let path = CString::new(path.as_os_str().as_encoded_bytes()).map_err(io::Error::other)?;
        open(libc::AT_FDCWD, &path, libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC).map(Self)
    }

    /// The directory `name` in this one.
    pub(super) fn directory(&self, name: &str) -> io::Result<Opened<Self>> {
        Ok(match self.at(name, DIRECTORY)? {
            Opened::Found(file) if file.metadata()?.is_dir() => Opened::Found(Self(file)),
            Opened::Found(_) | Opened::Refused => Opened::Refused,
            Opened::Missing => Opened::Missing,
        })
    }

    /// The regular file `name` in this one.
    pub(super) fn file(&self, name: &str) -> io::Result<Opened<File>> {
        if !self.regular(name)? {
            return Ok(Opened::Refused);
        }
        Ok(match self.at(name, FILE)? {
            // Checked again on the handle: what was looked up may have been swapped since.
            Opened::Found(file) if file.metadata()?.is_file() => Opened::Found(file),
            Opened::Found(_) | Opened::Refused => Opened::Refused,
            Opened::Missing => Opened::Missing,
        })
    }

    /// Whether `name` is a regular file or missing, looked up without following it: a device or a FIFO is never opened.
    fn regular(&self, name: &str) -> io::Result<bool> {
        let name = CString::new(name).map_err(io::Error::other)?;
        // SAFETY: an all-zero `stat` is a valid value to overwrite.
        let mut stat: libc::stat = unsafe { std::mem::zeroed() };
        // SAFETY: the descriptor is open, `name` is NUL-terminated, and `stat` is writable; all outlive the call.
        let result = unsafe { libc::fstatat(self.0.as_raw_fd(), name.as_ptr(), &mut stat, libc::AT_SYMLINK_NOFOLLOW) };
        if result == 0 {
            return Ok(stat.st_mode & libc::S_IFMT == libc::S_IFREG);
        }
        let error = io::Error::last_os_error();
        match error.kind() {
            io::ErrorKind::NotFound => Ok(true),
            _ => Err(error),
        }
    }

    fn at(&self, name: &str, flags: libc::c_int) -> io::Result<Opened<File>> {
        let name = CString::new(name).map_err(io::Error::other)?;
        match open(self.0.as_raw_fd(), &name, flags) {
            Ok(file) => Ok(Opened::Found(file)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Opened::Missing),
            // A link, refused by O_NOFOLLOW, or a name that isn't a directory.
            Err(error) if matches!(error.raw_os_error(), Some(libc::ELOOP | libc::ENOTDIR | libc::ENXIO)) => Ok(Opened::Refused),
            Err(error) => Err(error),
        }
    }
}

fn open(directory: libc::c_int, name: &CString, flags: libc::c_int) -> io::Result<File> {
    // SAFETY: `name` is NUL-terminated and outlives the call, and `directory` is open or `AT_FDCWD`.
    let descriptor = unsafe { libc::openat(directory, name.as_ptr(), flags) };
    if descriptor < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the descriptor was just opened and nothing else owns it.
    Ok(unsafe { File::from_raw_fd(descriptor) })
}

/// Clones `file` to `destination`, which shares its blocks, where APFS can: whether it did.
#[cfg(target_vendor = "apple")]
pub(super) fn clone(file: &File, destination: &Path) -> bool {
    let Ok(destination) = CString::new(destination.as_os_str().as_encoded_bytes()) else {
        return false;
    };
    // SAFETY: the descriptor is open and `destination` is NUL-terminated; both outlive the call.
    unsafe { libc::fclonefileat(file.as_raw_fd(), libc::AT_FDCWD, destination.as_ptr(), 0) == 0 }
}

/// Elsewhere the copy is written.
#[cfg(not(target_vendor = "apple"))]
pub(super) fn clone(_: &File, _: &Path) -> bool {
    false
}
