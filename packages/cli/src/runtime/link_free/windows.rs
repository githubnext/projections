//! The walk on Windows, which has no `openat`: each name opened with `NtCreateFile` relative to its directory's handle,
//! as itself rather than what a symlink or junction names (`FILE_OPEN_REPARSE_POINT`, `OBJ_DONT_REPARSE`), and refused
//! when it is a reparse point. Each directory is held without delete sharing, so it can't be renamed or replaced while
//! the walk goes on, and a directory turned into a junction in place can't redirect the next open, which resolves one
//! name inside the directory the held handle has open.

use std::{
    fs::{File, OpenOptions},
    io,
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::{AsRawHandle, FromRawHandle},
    },
    path::Path,
};

use windows_sys::{
    Wdk::{
        Foundation::OBJECT_ATTRIBUTES,
        Storage::FileSystem::{
            FILE_DIRECTORY_FILE, FILE_NON_DIRECTORY_FILE, FILE_OPEN, FILE_OPEN_REPARSE_POINT, FILE_SYNCHRONOUS_IO_NONALERT,
            NtCreateFile,
        },
    },
    Win32::{
        Foundation::{
            HANDLE, NTSTATUS, OBJ_CASE_INSENSITIVE, OBJ_DONT_REPARSE, STATUS_FILE_IS_A_DIRECTORY, STATUS_NOT_A_DIRECTORY,
            STATUS_OBJECT_NAME_INVALID, STATUS_OBJECT_NAME_NOT_FOUND, STATUS_OBJECT_PATH_NOT_FOUND,
            STATUS_REPARSE_POINT_ENCOUNTERED, STATUS_STOPPED_ON_SYMLINK, UNICODE_STRING,
        },
        Storage::FileSystem::{
            FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_GENERIC_READ, FILE_LIST_DIRECTORY,
            FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TRAVERSE, SYNCHRONIZE,
        },
        System::IO::IO_STATUS_BLOCK,
    },
};

use super::Opened;

/// What a directory held open needs: to list it, traverse it and read its attributes, synchronously.
const DIRECTORY_ACCESS: u32 = FILE_LIST_DIRECTORY | FILE_TRAVERSE | FILE_READ_ATTRIBUTES | SYNCHRONIZE;

/// A directory held open.
pub(super) struct Directory(File);

impl Directory {
    /// The root, opened by its path as the request gives it (following a link it may itself be, as the SDKs do).
    pub(super) fn root(path: &Path) -> io::Result<Self> {
        OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)
            .map(Self)
    }

    /// The directory `name` in this one.
    pub(super) fn directory(&self, name: &str) -> io::Result<Opened<Self>> {
        Ok(match self.at(name, DIRECTORY_ACCESS, FILE_DIRECTORY_FILE)? {
            Opened::Found(file) if plain(&file, true)? => Opened::Found(Self(file)),
            Opened::Found(_) | Opened::Refused => Opened::Refused,
            Opened::Missing => Opened::Missing,
        })
    }

    /// The regular file `name` in this one.
    pub(super) fn file(&self, name: &str) -> io::Result<Opened<File>> {
        Ok(match self.at(name, FILE_GENERIC_READ, FILE_NON_DIRECTORY_FILE)? {
            Opened::Found(file) if plain(&file, false)? => Opened::Found(file),
            Opened::Found(_) | Opened::Refused => Opened::Refused,
            Opened::Missing => Opened::Missing,
        })
    }

    fn at(&self, name: &str, access: u32, options: u32) -> io::Result<Opened<File>> {
        let wide: Vec<u16> = name.encode_utf16().collect();
        let length = u16::try_from(wide.len() * 2).map_err(|_| io::Error::other("A name too long for Windows"))?;
        let unicode = UNICODE_STRING {
            Length: length,
            MaximumLength: length,
            Buffer: wide.as_ptr().cast_mut(),
        };
        let attributes = OBJECT_ATTRIBUTES {
            Length: u32::try_from(std::mem::size_of::<OBJECT_ATTRIBUTES>()).map_err(io::Error::other)?,
            RootDirectory: self.0.as_raw_handle() as HANDLE,
            ObjectName: &unicode,
            Attributes: OBJ_CASE_INSENSITIVE | OBJ_DONT_REPARSE,
            SecurityDescriptor: std::ptr::null(),
            SecurityQualityOfService: std::ptr::null(),
        };
        let mut handle: HANDLE = std::ptr::null_mut();
        let mut status_block = IO_STATUS_BLOCK::default();
        // SAFETY: every pointer is to a value that outlives the call, `RootDirectory` is an open handle, and `handle`
        // receives a new handle only on success.
        let status: NTSTATUS = unsafe {
            NtCreateFile(
                &mut handle,
                access,
                &attributes,
                &mut status_block,
                std::ptr::null(),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                FILE_OPEN,
                options | FILE_SYNCHRONOUS_IO_NONALERT | FILE_OPEN_REPARSE_POINT,
                std::ptr::null(),
                0,
            )
        };
        Ok(match status {
            // SAFETY: the handle was just opened and nothing else owns it.
            ok if ok >= 0 => Opened::Found(unsafe { File::from_raw_handle(handle.cast()) }),
            STATUS_OBJECT_NAME_NOT_FOUND | STATUS_OBJECT_PATH_NOT_FOUND | STATUS_OBJECT_NAME_INVALID => Opened::Missing,
            STATUS_REPARSE_POINT_ENCOUNTERED | STATUS_STOPPED_ON_SYMLINK | STATUS_NOT_A_DIRECTORY | STATUS_FILE_IS_A_DIRECTORY => {
                Opened::Refused
            }
            failed => return Err(io::Error::other(format!("NtCreateFile failed with status {:#010x}", failed as u32))),
        })
    }
}

/// Whether the opened `file` is no reparse point and is a directory, or a regular file, as `directory` says.
fn plain(file: &File, directory: bool) -> io::Result<bool> {
    let metadata = file.metadata()?;
    let kind = if directory { metadata.is_dir() } else { metadata.is_file() };
    Ok(kind && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0)
}

/// Windows clones only on ReFS, so the copy is written.
pub(super) fn clone(_: &File, _: &Path) -> bool {
    false
}
