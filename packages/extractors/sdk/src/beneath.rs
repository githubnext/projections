//! Opening a file below a directory without following a link at any component. Each directory on the way is opened
//! relative to the handle of the one before it and held open while the next is opened inside it, so a directory
//! swapped for a symlink or a junction after a path was checked can't lead a read anywhere else: there is no window
//! between a check and the open it guards. The .NET SDK's `NoFollow.OpenBeneath` does the same, with the same errors.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use crate::paths::SEPARATORS;

/// The regular file `relative` (`/`-separated, and on Windows also `\`) below the directory `root`, opened to read,
/// reached without following a symlink or a junction at any component below `root`. `root` itself is opened as given,
/// following a link it may be. On Unix each directory is opened with `openat` relative to the one before it, refusing
/// a link (`O_NOFOLLOW | O_DIRECTORY`), and only to search it (`O_PATH` or `O_SEARCH`) when it may be searched but not
/// read, as a lookup by path allows; the file is opened without blocking, so a FIFO swapped in is refused rather than
/// waited on. On Windows each component is opened with `NtCreateFile` relative to the handle of the directory before
/// it, as itself rather than what a reparse point names (`FILE_OPEN_REPARSE_POINT`, `OBJ_DONT_REPARSE`), and each
/// directory is held to traverse, without delete sharing, until the file is open.
///
/// Fails, keeping the operating system's error kind (`NotFound` for a missing component), when a component can't be
/// opened, a directory on the way is a link or not a directory, or the file isn't a regular file; with
/// `InvalidInput` when `relative` is empty, rooted, or climbs with `..`.
pub fn open_beneath(root: &Path, relative: &str) -> io::Result<File> {
    let (names, path) = names(root, relative)?;
    let (name, directories) = names.split_last().expect("names are never empty");
    let parent = walk(root, directories, &path)?;
    platform::file(&parent, name, &path)
}

/// The target of the symlink `relative` below the directory `root`, read relative to the directory holding it, which
/// is reached as [`open_beneath`] reaches a file's: without following a link at any component below `root`. On Windows
/// a symbolic link's or junction's target reads as [`std::fs::read_link`] reads it.
pub fn read_link_beneath(root: &Path, relative: &str) -> io::Result<PathBuf> {
    link_beneath(root, relative).map(|link| link.target)
}

/// [`read_link_beneath`], with the identity of the link the target was read from, so a caller can tell it is the link
/// it inspected earlier. On Unix the link's metadata is read relative to the same held directory before and after its
/// target, and the read fails when they differ.
pub fn link_beneath(root: &Path, relative: &str) -> io::Result<Link> {
    let (names, path) = names(root, relative)?;
    let (name, directories) = names.split_last().expect("names are never empty");
    let parent = walk(root, directories, &path)?;
    platform::link(&parent, name, &path)
}

/// A link read below a root ([`link_beneath`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// The link's target, as the link holds it.
    pub target: PathBuf,
    /// On Unix, which link it is; elsewhere `None`.
    pub identity: Option<LinkIdentity>,
}

/// Which link a [`Link`] was read from: its device and inode, and its change time, which a rename or a replacement
/// changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LinkIdentity {
    /// The device holding the link.
    pub device: u64,
    /// The link's inode on that device.
    pub inode: u64,
    /// When the link last changed, in seconds since the Unix epoch.
    pub changed: i64,
    /// The nanoseconds of [`LinkIdentity::changed`].
    pub changed_nanoseconds: i64,
}

#[cfg(unix)]
impl From<&std::fs::Metadata> for LinkIdentity {
    /// The identity of the link `metadata` describes, as [`std::fs::symlink_metadata`] read it.
    fn from(metadata: &std::fs::Metadata) -> Self {
        use std::os::unix::fs::MetadataExt;
        Self {
            device: metadata.dev(),
            inode: metadata.ino(),
            changed: metadata.ctime(),
            changed_nanoseconds: metadata.ctime_nsec(),
        }
    }
}

/// The components of `relative`, without empty and `.` ones, and the path they name below `root`, for errors.
fn names<'a>(root: &Path, relative: &'a str) -> io::Result<(Vec<&'a str>, PathBuf)> {
    let invalid = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Path must stay within the repository: {relative}"),
        )
    };
    if relative.contains('\0') || relative.starts_with(SEPARATORS) || (cfg!(windows) && relative.as_bytes().get(1) == Some(&b':')) {
        return Err(invalid());
    }
    let names: Vec<&str> = relative.split(SEPARATORS).filter(|name| !name.is_empty() && *name != ".").collect();
    if names.is_empty() || names.contains(&"..") {
        return Err(invalid());
    }
    let path = names.iter().fold(root.to_path_buf(), |path, name| path.join(name));
    Ok((names, path))
}

/// The directory `directories` names below `root`, each opened relative to the one before it, refusing a link.
fn walk(root: &Path, directories: &[&str], path: &Path) -> io::Result<File> {
    let mut directory = platform::root(root).map_err(|error| cannot_open(path, error))?;
    let mut cursor = root.to_path_buf();
    for name in directories {
        cursor.push(name);
        directory = platform::directory(&directory, name, path, &cursor)?;
        after_directory_checked(&cursor);
    }
    Ok(directory)
}

/// `error`, said as failing to open `path`, keeping its kind.
fn cannot_open(path: &Path, error: io::Error) -> io::Error {
    io::Error::new(error.kind(), format!("Cannot open {}: {error}", path.display()))
}

/// Opening `path` failed because `component`, a directory on the way, is a link or not a directory.
fn not_a_directory(path: &Path, component: &Path, kind: io::ErrorKind) -> io::Error {
    io::Error::new(
        kind,
        format!(
            "Cannot open {}: {} is a symlink or not a directory",
            path.display(),
            component.display()
        ),
    )
}

/// The file at `path` is a link, a directory, or anything else but a regular file.
fn not_regular(path: &Path) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, format!("Not a regular file: {}", path.display()))
}

/// A test's hook, called with a directory's path.
#[cfg(test)]
type Hook = Box<dyn Fn(&Path)>;

#[cfg(test)]
thread_local! {
    /// For tests: called with each directory's path once the walk has opened and checked it and while it holds it, so
    /// a test can change the directory before the walk goes on.
    pub(crate) static AFTER_DIRECTORY_CHECKED: std::cell::RefCell<Option<Hook>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn after_directory_checked(directory: &Path) {
    AFTER_DIRECTORY_CHECKED.with(|hook| {
        if let Some(hook) = hook.borrow().as_ref() {
            hook(directory);
        }
    });
}

#[cfg(not(test))]
fn after_directory_checked(_: &Path) {}

#[cfg(unix)]
mod platform {
    use std::ffi::{CString, OsString};
    use std::fs::{File, OpenOptions};
    use std::io;
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::unix::ffi::OsStringExt;
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::{Path, PathBuf};

    use super::{Link, LinkIdentity, cannot_open, not_a_directory, not_regular};

    /// A directory held open to open the next component in: never through a link.
    const DIRECTORY: libc::c_int = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;

    /// The file at the end: never through a link, and without blocking, so a FIFO swapped in is refused rather than
    /// waited on.
    const FILE: libc::c_int = libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC;

    /// The bytes a symlink's target is first read into; a longer one is read again into twice the room.
    const LINK_BYTES: usize = 256;

    /// The flag that opens a directory only to look names up in it (`O_PATH` on Linux, `O_SEARCH` on macOS and
    /// FreeBSD), for a directory its owner may search but not read (mode `0111`), as a lookup by path may.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    const SEARCH: Option<libc::c_int> = Some(libc::O_PATH);
    #[cfg(any(target_vendor = "apple", target_os = "freebsd"))]
    const SEARCH: Option<libc::c_int> = Some(libc::O_SEARCH);
    #[cfg(not(any(target_os = "linux", target_os = "android", target_vendor = "apple", target_os = "freebsd")))]
    const SEARCH: Option<libc::c_int> = None;

    /// `open`, and when it's refused permission to read a directory, the same open only to search it ([`SEARCH`]).
    fn searchable(open: impl Fn(libc::c_int) -> io::Result<File>) -> io::Result<File> {
        match (open(0), SEARCH) {
            (Err(error), Some(search)) if error.raw_os_error() == Some(libc::EACCES) => open(search),
            (opened, _) => opened,
        }
    }

    pub(super) fn root(root: &Path) -> io::Result<File> {
        searchable(|search| OpenOptions::new().read(true).custom_flags(libc::O_DIRECTORY | search).open(root))
    }

    fn at(parent: &File, name: &str, flags: libc::c_int) -> io::Result<File> {
        let name = CString::new(name).map_err(io::Error::other)?;
        // SAFETY: `name` is NUL-terminated and outlives the call, and `parent` is open.
        let descriptor = unsafe { libc::openat(parent.as_raw_fd(), name.as_ptr(), flags) };
        if descriptor < 0 {
            Err(io::Error::last_os_error())
        } else {
            // SAFETY: the descriptor was just opened and nothing else owns it.
            Ok(unsafe { File::from_raw_fd(descriptor) })
        }
    }

    /// Whether `error` is what `openat` answers when `O_NOFOLLOW` met a link (`ELOOP`, or `EMLINK` on FreeBSD) or
    /// `O_DIRECTORY` met something else (`ENOTDIR`).
    fn link_or_not_directory(error: &io::Error) -> bool {
        matches!(error.raw_os_error(), Some(libc::ELOOP | libc::EMLINK | libc::ENOTDIR))
    }

    pub(super) fn directory(parent: &File, name: &str, path: &Path, component: &Path) -> io::Result<File> {
        let directory = searchable(|search| at(parent, name, DIRECTORY | search)).map_err(|error| {
            if link_or_not_directory(&error) {
                not_a_directory(path, component, error.kind())
            } else {
                cannot_open(path, error)
            }
        })?;
        // `O_DIRECTORY` refuses anything else; checked again on the handle, whichever flags opened it.
        if directory.metadata()?.is_dir() {
            Ok(directory)
        } else {
            Err(not_a_directory(path, component, io::ErrorKind::InvalidInput))
        }
    }

    pub(super) fn file(parent: &File, name: &str, path: &Path) -> io::Result<File> {
        let file = at(parent, name, FILE).map_err(|error| cannot_open(path, error))?;
        if file.metadata()?.is_file() {
            Ok(file)
        } else {
            Err(not_regular(path))
        }
    }

    /// The identity of `name` in `parent`, not following it.
    fn identity(parent: &File, name: &CString, path: &Path) -> io::Result<LinkIdentity> {
        let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
        // SAFETY: `name` is NUL-terminated, `stat` has room for the result, and `parent` is open.
        if unsafe { libc::fstatat(parent.as_raw_fd(), name.as_ptr(), stat.as_mut_ptr(), libc::AT_SYMLINK_NOFOLLOW) } < 0 {
            let error = io::Error::last_os_error();
            return Err(io::Error::new(
                error.kind(),
                format!("Cannot read the link {}: {error}", path.display()),
            ));
        }
        // SAFETY: `fstatat` succeeded, so it filled `stat`.
        let stat = unsafe { stat.assume_init() };
        // As the standard library's `MetadataExt` widens them, so they compare with its values.
        #[allow(clippy::cast_sign_loss, clippy::unnecessary_cast, clippy::useless_conversion)]
        Ok(LinkIdentity {
            device: stat.st_dev as u64,
            inode: stat.st_ino as u64,
            changed: stat.st_ctime as i64,
            changed_nanoseconds: stat.st_ctime_nsec as i64,
        })
    }

    fn target(parent: &File, name: &CString, path: &Path) -> io::Result<PathBuf> {
        let mut room = LINK_BYTES;
        loop {
            let mut buffer = vec![0u8; room];
            // SAFETY: `name` is NUL-terminated, `buffer` holds `room` bytes, and `parent` is open.
            let read = unsafe { libc::readlinkat(parent.as_raw_fd(), name.as_ptr(), buffer.as_mut_ptr().cast(), room) };
            if read < 0 {
                let error = io::Error::last_os_error();
                return Err(io::Error::new(
                    error.kind(),
                    format!("Cannot read the link {}: {error}", path.display()),
                ));
            }
            let read = read.unsigned_abs();
            if read < room {
                buffer.truncate(read);
                return Ok(PathBuf::from(OsString::from_vec(buffer)));
            }
            room *= 2;
        }
    }

    pub(super) fn link(parent: &File, name: &str, path: &Path) -> io::Result<Link> {
        let name = CString::new(name).map_err(io::Error::other)?;
        let before = identity(parent, &name, path)?;
        let target = target(parent, &name, path)?;
        if identity(parent, &name, path)? == before {
            Ok(Link {
                target,
                identity: Some(before),
            })
        } else {
            Err(io::Error::other(format!("The link {} changed while it was read", path.display())))
        }
    }
}

#[cfg(windows)]
mod platform {
    use std::ffi::{OsStr, OsString};
    use std::fs::{File, OpenOptions};
    use std::io;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use std::os::windows::io::{AsRawHandle, FromRawHandle};
    use std::path::{Path, PathBuf};

    use windows_sys::Wdk::Foundation::OBJECT_ATTRIBUTES;
    use windows_sys::Wdk::Storage::FileSystem::{
        FILE_DIRECTORY_FILE, FILE_NON_DIRECTORY_FILE, FILE_OPEN, FILE_OPEN_REPARSE_POINT, FILE_SYNCHRONOUS_IO_NONALERT, NtCreateFile,
    };
    use windows_sys::Win32::Foundation::{
        HANDLE, NTSTATUS, OBJ_CASE_INSENSITIVE, OBJ_DONT_REPARSE, OBJECT_ATTRIBUTE_FLAGS, RtlNtStatusToDosError,
        STATUS_FILE_IS_A_DIRECTORY, STATUS_NOT_A_DIRECTORY, STATUS_OBJECT_NAME_INVALID, STATUS_REPARSE_POINT_ENCOUNTERED, UNICODE_STRING,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ACCESS_RIGHTS, FILE_ATTRIBUTE_DEVICE, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_GENERIC_READ, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_MODE, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TRAVERSE,
        FILE_TYPE_DISK, GetFileType, SYNCHRONIZE,
    };
    use windows_sys::Win32::System::IO::{DeviceIoControl, IO_STATUS_BLOCK};

    use super::{Link, cannot_open, not_a_directory, not_regular};

    /// What a directory held open needs: to open names in it and read its attributes, not to list it, so a directory
    /// one may traverse but not list is walked as a lookup by path walks it.
    const DIRECTORY_ACCESS: FILE_ACCESS_RIGHTS = FILE_TRAVERSE | FILE_READ_ATTRIBUTES | SYNCHRONIZE;

    /// A directory held open may be read and written by others, but not renamed or deleted while the walk holds it.
    const DIRECTORY_SHARE: FILE_SHARE_MODE = FILE_SHARE_READ | FILE_SHARE_WRITE;

    /// How a component on the way is opened: case-insensitively, as Windows' own path opens are, and failing rather
    /// than following a reparse point.
    const OPENING: OBJECT_ATTRIBUTE_FLAGS = OBJ_CASE_INSENSITIVE | OBJ_DONT_REPARSE;

    /// The file at the end is shared as the standard library shares the files it opens.
    const FILE_SHARE: FILE_SHARE_MODE = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;

    pub(super) fn root(root: &Path) -> io::Result<File> {
        OpenOptions::new()
            .access_mode(DIRECTORY_ACCESS)
            .share_mode(DIRECTORY_SHARE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(root)
    }

    /// Opens `name`, one component, relative to the directory `parent` has open, as itself: a reparse point is opened,
    /// never followed, or, with `OBJ_DONT_REPARSE` among `flags`, the open fails with `STATUS_REPARSE_POINT_ENCOUNTERED`.
    fn relative(
        parent: &File,
        name: &str,
        access: FILE_ACCESS_RIGHTS,
        share: FILE_SHARE_MODE,
        kind: u32,
        flags: OBJECT_ATTRIBUTE_FLAGS,
    ) -> Result<File, NTSTATUS> {
        let wide: Vec<u16> = OsStr::new(name).encode_wide().collect();
        let Ok(bytes) = u16::try_from(wide.len() * 2) else {
            return Err(STATUS_OBJECT_NAME_INVALID);
        };
        let unicode = UNICODE_STRING {
            Length: bytes,
            MaximumLength: bytes,
            Buffer: wide.as_ptr().cast_mut(),
        };
        let attributes = OBJECT_ATTRIBUTES {
            Length: u32::try_from(size_of::<OBJECT_ATTRIBUTES>()).expect("OBJECT_ATTRIBUTES is small"),
            RootDirectory: parent.as_raw_handle() as HANDLE,
            ObjectName: &unicode,
            Attributes: flags,
            SecurityDescriptor: std::ptr::null(),
            SecurityQualityOfService: std::ptr::null(),
        };
        let mut status_block = IO_STATUS_BLOCK::default();
        let mut handle: HANDLE = std::ptr::null_mut();
        // SAFETY: every pointer names a live, initialized value for the duration of the call, and `parent` is open.
        let status = unsafe {
            NtCreateFile(
                &mut handle,
                access,
                &attributes,
                &mut status_block,
                std::ptr::null(),
                0,
                share,
                FILE_OPEN,
                kind | FILE_SYNCHRONOUS_IO_NONALERT | FILE_OPEN_REPARSE_POINT,
                std::ptr::null(),
                0,
            )
        };
        if status >= 0 {
            // SAFETY: the handle was just opened and nothing else owns it.
            Ok(unsafe { File::from_raw_handle(handle.cast()) })
        } else {
            Err(status)
        }
    }

    /// `status`, a failed open's, as the Windows error it stands for.
    fn error(status: NTSTATUS) -> io::Error {
        // SAFETY: a pure conversion between status codes.
        let code = unsafe { RtlNtStatusToDosError(status) };
        io::Error::from_raw_os_error(i32::try_from(code).unwrap_or(i32::MAX))
    }

    fn attributes(file: &File) -> io::Result<u32> {
        Ok(file.metadata()?.file_attributes())
    }

    pub(super) fn directory(parent: &File, name: &str, path: &Path, component: &Path) -> io::Result<File> {
        match relative(parent, name, DIRECTORY_ACCESS, DIRECTORY_SHARE, FILE_DIRECTORY_FILE, OPENING) {
            Ok(directory)
                if attributes(&directory)? & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT) == FILE_ATTRIBUTE_DIRECTORY =>
            {
                Ok(directory)
            }
            Ok(_) => Err(not_a_directory(path, component, io::ErrorKind::InvalidInput)),
            Err(status) if status == STATUS_REPARSE_POINT_ENCOUNTERED || status == STATUS_NOT_A_DIRECTORY => {
                Err(not_a_directory(path, component, error(status).kind()))
            }
            Err(status) => Err(cannot_open(path, error(status))),
        }
    }

    pub(super) fn file(parent: &File, name: &str, path: &Path) -> io::Result<File> {
        let file = match relative(parent, name, FILE_GENERIC_READ, FILE_SHARE, FILE_NON_DIRECTORY_FILE, OPENING) {
            Ok(file) => file,
            Err(status) if status == STATUS_REPARSE_POINT_ENCOUNTERED || status == STATUS_FILE_IS_A_DIRECTORY => {
                return Err(not_regular(path));
            }
            Err(status) => return Err(cannot_open(path, error(status))),
        };
        // SAFETY: the handle is open for as long as `file` is.
        let disk = unsafe { GetFileType(file.as_raw_handle() as HANDLE) } == FILE_TYPE_DISK;
        let special = FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_DEVICE;
        if disk && attributes(&file)? & special == 0 {
            Ok(file)
        } else {
            Err(not_regular(path))
        }
    }

    /// `IO_REPARSE_TAG_SYMLINK`: a symbolic link's reparse point.
    const IO_REPARSE_TAG_SYMLINK: u32 = 0xA000_000C;

    /// `IO_REPARSE_TAG_MOUNT_POINT`: a junction's reparse point.
    const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;

    /// `FSCTL_GET_REPARSE_POINT`.
    const GET_REPARSE_POINT: u32 = 0x0009_00A8;

    /// `MAXIMUM_REPARSE_DATA_BUFFER_SIZE`: the most a reparse point's data holds.
    const REPARSE_BYTES: usize = 16 * 1024;

    /// `SYMLINK_FLAG_RELATIVE`: a symbolic link whose target is relative to its directory.
    const RELATIVE: u32 = 1;

    /// `\??\`, the namespace prefix of an absolute target, as UTF-16.
    const NT_PREFIX: [u16; 4] = [b'\\' as u16, b'?' as u16, b'?' as u16, b'\\' as u16];

    fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
        Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
    }

    fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
    }

    /// The target a reparse point's data (`REPARSE_DATA_BUFFER`) names, as [`std::fs::read_link`] reads it: a
    /// symbolic link's or junction's substitute name, its `\??\` prefix made a plain path where that is the same path.
    fn reparse_target(data: &[u8]) -> Option<PathBuf> {
        let (names, relative) = match u32_at(data, 0)? {
            IO_REPARSE_TAG_SYMLINK => (20, u32_at(data, 16)? & RELATIVE != 0),
            IO_REPARSE_TAG_MOUNT_POINT => (16, false),
            _ => return None,
        };
        let (offset, length) = (usize::from(u16_at(data, 8)?), usize::from(u16_at(data, 10)?));
        let start = names + offset;
        let name: Vec<u16> = data
            .get(start..start + length)?
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        if !relative && name.starts_with(&NT_PREFIX) {
            let mut verbatim = name;
            verbatim[1] = u16::from(b'\\');
            Some(crate::paths::simplified(PathBuf::from(OsString::from_wide(&verbatim))))
        } else {
            Some(PathBuf::from(OsString::from_wide(&name)))
        }
    }

    pub(super) fn link(parent: &File, name: &str, path: &Path) -> io::Result<Link> {
        let cannot_read = |error: io::Error| io::Error::new(error.kind(), format!("Cannot read the link {}: {error}", path.display()));
        // The link itself, by its name in the held directory, whether it names a file or a directory.
        let link = relative(
            parent,
            name,
            FILE_READ_ATTRIBUTES | SYNCHRONIZE,
            FILE_SHARE,
            0,
            OBJ_CASE_INSENSITIVE,
        )
        .map_err(|status| cannot_read(error(status)))?;
        let mut data = vec![0u8; REPARSE_BYTES];
        let mut returned = 0u32;
        // SAFETY: `data` holds `REPARSE_BYTES` bytes, and the handle is open for as long as `link` is.
        let read = unsafe {
            DeviceIoControl(
                link.as_raw_handle() as HANDLE,
                GET_REPARSE_POINT,
                std::ptr::null(),
                0,
                data.as_mut_ptr().cast(),
                u32::try_from(REPARSE_BYTES).expect("the reparse data size fits"),
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        if read == 0 {
            return Err(cannot_read(io::Error::last_os_error()));
        }
        data.truncate(usize::try_from(returned).unwrap_or(0));
        let target = reparse_target(&data).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Not a symbolic link or junction: {}", path.display()),
            )
        })?;
        Ok(Link { target, identity: None })
    }
}

#[cfg(not(any(unix, windows)))]
mod platform {
    use std::fs::File;
    use std::io;
    use std::path::{Path, PathBuf};

    fn unsupported() -> io::Error {
        io::Error::new(
            io::ErrorKind::Unsupported,
            "Opening a file without following links needs Unix or Windows",
        )
    }

    pub(super) fn root(_: &Path) -> io::Result<File> {
        Err(unsupported())
    }

    pub(super) fn directory(_: &File, _: &str, _: &Path, _: &Path) -> io::Result<File> {
        Err(unsupported())
    }

    pub(super) fn file(_: &File, _: &str, _: &Path) -> io::Result<File> {
        Err(unsupported())
    }

    pub(super) fn link(_: &File, _: &str, _: &Path) -> io::Result<super::Link> {
        Err(unsupported())
    }
}

#[cfg(test)]
mod tests;
