//! Renderer build limits and the format of their saved records.

/// The output lines kept per build.
pub(super) const MAX_LINES: usize = 2000;
/// The longest output line kept, in characters.
pub(super) const MAX_LINE: usize = 4000;
/// The most entries (files, folders and links) a scan of a renderer's sources visits: past it, the scan is incomplete
/// and says nothing about the rest.
pub(super) const MAX_SCANNED_ENTRIES: usize = 10_000;
/// The format of a saved record of a renderer's last successful build: a record in another format is ignored.
pub(super) const RECORD_VERSION: u64 = 1;
/// The per-user cache directory the records are saved in.
pub(super) const RECORDS_DIRECTORY: &str = "renderer-builds";
/// The hexadecimal digits of a renderer package's path digest that name its record.
pub(super) const RECORD_NAME_LENGTH: usize = 24;
/// The most decimal digits of a process id a writer file names.
#[cfg(unix)]
pub(super) const PROCESS_ID_DIGITS: usize = 20;
/// The extension of the file a build process locks while it writes a package's bundle.
pub(super) const WRITER_EXTENSION: &str = "writer";
