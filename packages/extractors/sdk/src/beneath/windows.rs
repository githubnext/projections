//! [`super::open_beneath`] on Windows: `NtCreateFile` relative to each held directory.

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
    HANDLE, NTSTATUS, OBJ_CASE_INSENSITIVE, OBJ_DONT_REPARSE, OBJECT_ATTRIBUTE_FLAGS, RtlNtStatusToDosError, STATUS_FILE_IS_A_DIRECTORY,
    STATUS_NOT_A_DIRECTORY, STATUS_OBJECT_NAME_INVALID, STATUS_REPARSE_POINT_ENCOUNTERED, UNICODE_STRING,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ACCESS_RIGHTS, FILE_ATTRIBUTE_DEVICE, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_TAG_INFO,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_GENERIC_READ, FILE_ID_INFO, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_MODE, FILE_SHARE_READ,
    FILE_SHARE_WRITE, FILE_TRAVERSE, FILE_TYPE_DISK, FileAttributeTagInfo, FileIdInfo, GetFileInformationByHandleEx, GetFileType,
    SYNCHRONIZE,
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

/// Opens `name`, one component, relative to the directory `parent` has open, with the open options `kind`: with
/// `FILE_OPEN_REPARSE_POINT` among them a reparse point is opened as itself, never followed; with `OBJ_DONT_REPARSE`
/// among `flags`, an open that would follow one fails with `STATUS_REPARSE_POINT_ENCOUNTERED`.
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
            kind | FILE_SYNCHRONOUS_IO_NONALERT,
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

/// The tag bit (`IsReparseTagNameSurrogate`) of a reparse point that names another file or directory: a symbolic
/// link or a junction, as the standard library's `is_symlink` tells them, rather than data a file system filter
/// presents in place (a compressed or deduplicated file, or a cloud placeholder).
const NAME_SURROGATE: u32 = 0x2000_0000;

/// Whether a reparse point with `tag` names another file or directory.
pub(super) fn surrogate(tag: u32) -> bool {
    tag & NAME_SURROGATE != 0
}

/// What a component opened as itself is.
#[derive(PartialEq)]
enum Kind {
    /// Neither a link nor a reparse point.
    Plain,
    /// A symbolic link or a junction.
    Link,
    /// A reparse point whose file system filter presents its data in place.
    Data,
}

fn kind(file: &File) -> io::Result<Kind> {
    let mut info = FILE_ATTRIBUTE_TAG_INFO::default();
    // SAFETY: `info` has room for the class asked for, and the handle is open for as long as `file` is.
    let read = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle() as HANDLE,
            FileAttributeTagInfo,
            (&raw mut info).cast(),
            u32::try_from(size_of::<FILE_ATTRIBUTE_TAG_INFO>()).expect("the tag information is small"),
        )
    };
    if read == 0 {
        Err(io::Error::last_os_error())
    } else if info.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
        Ok(Kind::Plain)
    } else if surrogate(info.ReparseTag) {
        Ok(Kind::Link)
    } else {
        Ok(Kind::Data)
    }
}

/// Which file `file` is: its volume's serial number and its 128-bit file ID, which is unique on ReFS as well as NTFS
/// (the 64-bit index `GetFileInformationByHandle` gives isn't on ReFS). Fails when it can't be read, so a file whose
/// identity is unknown is never taken for another.
fn identity(file: &File) -> io::Result<(u64, [u8; 16])> {
    let mut info = FILE_ID_INFO::default();
    // SAFETY: `info` has room for the class asked for, and the handle is open for as long as `file` is.
    let read = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle() as HANDLE,
            FileIdInfo,
            (&raw mut info).cast(),
            u32::try_from(size_of::<FILE_ID_INFO>()).expect("the file ID information is small"),
        )
    };
    if read == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok((info.VolumeSerialNumber, info.FileId.Identifier))
    }
}

/// Why opening a component failed.
enum Failed {
    Status(NTSTATUS),
    Io(io::Error),
}

/// A test's hook, called with a component's name.
#[cfg(test)]
type NameHook = Box<dyn Fn(&str)>;

#[cfg(test)]
thread_local! {
    /// For tests: called with a component's name once it's open as itself, is a reparse point that isn't a link, and
    /// its name is held, before it's opened again as its filter presents it.
    pub(super) static AFTER_OPENED_AS_ITSELF: std::cell::RefCell<Option<NameHook>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn after_opened_as_itself(name: &str) {
    AFTER_OPENED_AS_ITSELF.with(|hook| {
        if let Some(hook) = hook.borrow().as_ref() {
            hook(name);
        }
    });
}

#[cfg(not(test))]
fn after_opened_as_itself(_: &str) {}

/// `name` in `parent`, opened as itself, or `None` when it's a symbolic link or a junction. A reparse point that
/// isn't one (a compressed, deduplicated or cloud file) is opened again, by its name in the same held directory, as
/// its file system filter presents it, and must still be the same file. Every handle returned shares as `share` says.
fn component(parent: &File, name: &str, access: FILE_ACCESS_RIGHTS, share: FILE_SHARE_MODE, kind: u32) -> Result<Option<File>, Failed> {
    let as_itself = |share| relative(parent, name, access, share, kind | FILE_OPEN_REPARSE_POINT, OBJ_CASE_INSENSITIVE);
    let itself = as_itself(share).map_err(Failed::Status)?;
    match self::kind(&itself).map_err(Failed::Io)? {
        Kind::Plain => return Ok(Some(itself)),
        Kind::Link => return Ok(None),
        Kind::Data => {}
    }
    let original = identity(&itself).map_err(Failed::Io)?;
    // Holds the name for the reopen: the same file, as itself, without delete sharing, so nothing can rename it and
    // put a link to it in its place. None when another handle already holds it for deletion.
    let guard = as_itself(share & !FILE_SHARE_DELETE)
        .ok()
        .filter(|guard| identity(guard).is_ok_and(|held| held == original));
    after_opened_as_itself(name);
    let presented = match relative(parent, name, access, share, kind, OPENING) {
        // Should `OBJ_DONT_REPARSE` refuse this reparse point too, it is opened without, but only while the guard holds
        // the name to the file opened as itself; the identity check below refuses anything else.
        Err(status) if status == STATUS_REPARSE_POINT_ENCOUNTERED && guard.is_some() => {
            relative(parent, name, access, share, kind, OBJ_CASE_INSENSITIVE).map_err(Failed::Status)?
        }
        opened => opened.map_err(Failed::Status)?,
    };
    drop(guard);
    let same = identity(&presented).map_err(Failed::Io)? == original;
    if same && self::kind(&presented).map_err(Failed::Io)? != Kind::Link {
        Ok(Some(presented))
    } else {
        Ok(None)
    }
}

pub(super) fn directory(parent: &File, name: &str, path: &Path, component: &Path) -> io::Result<File> {
    match self::component(parent, name, DIRECTORY_ACCESS, DIRECTORY_SHARE, FILE_DIRECTORY_FILE) {
        Ok(Some(directory)) if attributes(&directory)? & FILE_ATTRIBUTE_DIRECTORY != 0 => Ok(directory),
        Ok(_) => Err(not_a_directory(path, component, io::ErrorKind::InvalidInput)),
        Err(Failed::Status(status)) if status == STATUS_REPARSE_POINT_ENCOUNTERED || status == STATUS_NOT_A_DIRECTORY => {
            Err(not_a_directory(path, component, error(status).kind()))
        }
        Err(Failed::Status(status)) => Err(cannot_open(path, error(status))),
        Err(Failed::Io(failure)) => Err(cannot_open(path, failure)),
    }
}

pub(super) fn file(parent: &File, name: &str, path: &Path) -> io::Result<File> {
    let file = match component(parent, name, FILE_GENERIC_READ, FILE_SHARE, FILE_NON_DIRECTORY_FILE) {
        Ok(Some(file)) => file,
        Ok(None) => return Err(not_regular(path)),
        Err(Failed::Status(status)) if status == STATUS_REPARSE_POINT_ENCOUNTERED || status == STATUS_FILE_IS_A_DIRECTORY => {
            return Err(not_regular(path));
        }
        Err(Failed::Status(status)) => return Err(cannot_open(path, error(status))),
        Err(Failed::Io(failure)) => return Err(cannot_open(path, failure)),
    };
    // SAFETY: the handle is open for as long as `file` is.
    let disk = unsafe { GetFileType(file.as_raw_handle() as HANDLE) } == FILE_TYPE_DISK;
    if disk && attributes(&file)? & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_DEVICE) == 0 {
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
        FILE_OPEN_REPARSE_POINT,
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
