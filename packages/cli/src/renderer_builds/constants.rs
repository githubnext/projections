//! Renderer build limits and the format of their saved records.

/// The output lines kept per build.
pub(super) const MAX_LINES: usize = 2000;
/// The longest output line kept, in characters.
pub(super) const MAX_LINE: usize = 4000;
/// Why a renderer build's process starts, as the run's record of its starts says it.
pub(super) const BUILD: &str = "renderer build";
/// How long a renderer's `build.command` may run before the service stops it.
pub(super) const COMMAND_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(600);
/// How long a timed-out `build.command` has to stop before it's stopped forcefully.
pub(super) const KILL_GRACE: std::time::Duration = std::time::Duration::from_secs(5);
/// The start of a one-shot build's output kept, per stream, in bytes.
pub(super) const ONCE_OUTPUT_BYTES: usize = 64 * 1024;
/// The lines of a failed one-shot build's output its error repeats.
pub(super) const ONCE_REPORTED_LINES: usize = 12;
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
