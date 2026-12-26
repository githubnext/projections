//! The file an extractor publishes its one document to (`.decisions/0070-extractor-result-file.md`): named in the
//! request's `result`, in a private directory made for one attempt outside the analyzed tree, and read once the
//! extractor and every process it started have ended. An extractor that publishes nothing is read from stdout, as
//! before.

use std::{collections::BTreeMap, fs, io::Read, path::Path};

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

/// The result's name in its directory; the extractor writes [`TEMPORARY`] beside it and renames it.
const NAME: &str = "extraction.json";

/// What an extractor writes before it renames it to [`NAME`]: still there, the result was never committed.
const TEMPORARY: &str = "extraction.json.tmp";

/// Where a container sees the result's directory, mounted read-write.
pub(super) const CONTAINER_DIRECTORY: &str = "/result";

/// One attempt's result: its private directory, removed when this is dropped, and the most bytes it may hold.
pub(super) struct ResultFile {
    directory: super::temporary::Temporary,
    max_bytes: u64,
}

impl ResultFile {
    /// A fresh private directory in `parent` for a result of at most `max_bytes`, or `None` when none can be made: the
    /// extractor then writes its document to stdout, as one that doesn't read `result` does.
    pub(super) fn new(parent: &Path, max_bytes: u64) -> Option<Self> {
        Some(Self {
            directory: super::temporary::Temporary::new(parent)?,
            max_bytes,
        })
    }

    /// [`ResultFile::new`] for an extractor of `definition` run with `environment`: in its temporary directory's
    /// parent, outside the analyzed tree, bounded by the definition's `execution.maxOutputBytes`.
    pub(super) fn for_extractor(definition: &Value, environment: &BTreeMap<String, String>) -> Option<Self> {
        Self::new(&super::temporary::parent(environment), super::limits::output_bytes(definition))
    }

    pub(super) fn directory(&self) -> &Path {
        self.directory.path()
    }

    /// The request's `result`, naming the file by its path on this machine.
    fn on_host(&self) -> Value {
        self.field(&self.directory().join(NAME).to_string_lossy())
    }

    /// The request's `result`, naming the file where a container sees it, its directory mounted at [`CONTAINER_DIRECTORY`].
    pub(super) fn in_container(&self) -> Value {
        self.field(&format!("{CONTAINER_DIRECTORY}/{NAME}"))
    }

    fn field(&self, file: &str) -> Value {
        json!({"file": file, "maxBytes": self.max_bytes})
    }

    /// The document the extractor published, once it and its descendants have ended; `None` when it published nothing.
    /// Fails for a result left uncommitted, one that is a link or not a regular file, one over its bound, and one that
    /// isn't exactly one JSON document.
    pub(super) fn take(&self) -> Result<Option<Vec<u8>>> {
        read(self.directory(), self.max_bytes)
    }
}

/// Names `result`, if there is one, in `request`, by its path on this machine.
pub(super) fn name_in(request: &mut Value, result: Option<&ResultFile>) {
    if let Some(result) = result {
        request["result"] = result.on_host();
    }
}

/// What a process that was given `result` comes to once it and its descendants have ended: with a published result,
/// that document becomes what `read` kept, and what it wrote to stdout is only log, added to the run's `log` and returned
/// to show; without one, `read` is stdout as before, except that one that `succeeded` writing nothing there failed to
/// publish its result. Returns what to show of stdout, and why the process failed, if publishing failed it.
pub(super) fn settle(
    result: Option<&ResultFile>,
    read: &mut super::output::Bounded,
    log: Option<&Path>,
    succeeded: bool,
    program: impl Fn() -> String,
) -> (Vec<u8>, Option<anyhow::Error>) {
    let Some(result) = result else {
        return (Vec::new(), None);
    };
    match result.take() {
        Ok(Some(document)) => {
            let (whole, shown) = super::output::as_log(read, super::process::SHOWN_BYTES);
            if let Some(log) = log {
                super::output::append_to_log(log, &whole);
            }
            read.kept = document;
            read.failure = None;
            read.overflow = None;
            (shown, None)
        }
        Ok(None) if succeeded && read.failure.is_none() && read.kept.trim_ascii().is_empty() => {
            (Vec::new(), Some(anyhow!("{} exited without publishing a result", program())))
        }
        Ok(None) => (Vec::new(), None),
        Err(error) => (Vec::new(), Some(error)),
    }
}

/// [`ResultFile::take`] of the result in `directory`, of at most `max_bytes`.
fn read(directory: &Path, max_bytes: u64) -> Result<Option<Vec<u8>>> {
    let path = directory.join(NAME);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return if fs::symlink_metadata(directory.join(TEMPORARY)).is_ok() {
                Err(anyhow!(
                    "The extractor left an incomplete result: it wrote {TEMPORARY} but never renamed it to {NAME}"
                ))
            } else {
                Ok(None)
            };
        }
        Err(error) => return Err(anyhow!("The extractor's result can't be read: {error}")),
    };
    if metadata.file_type().is_symlink() {
        return Err(anyhow!("The extractor's result is a link, not a file it wrote"));
    } else if !metadata.is_file() {
        return Err(anyhow!("The extractor's result is not a regular file"));
    }
    // A failure report may be larger than an extraction may: one saying the extraction was too large, for one.
    let limit = max_bytes.max(super::constants::MAX_FAILURE_REPORT_BYTES);
    let mut bytes = Vec::new();
    fs::File::open(&path)
        .and_then(|file| file.take(limit.saturating_add(1)).read_to_end(&mut bytes))
        .map_err(|error| anyhow!("The extractor's result can't be read: {error}"))?;
    let over = bytes.len() as u64 > max_bytes;
    if bytes.len() as u64 > limit || (over && !is_failure_report(&bytes)) {
        let size = fs::metadata(&path).map_or(bytes.len() as u64, |metadata| metadata.len());
        return Err(anyhow!(
            "The extractor's result exceeds execution.maxOutputBytes ({max_bytes} bytes): it is {size} bytes"
        ));
    }
    one_document(&bytes)?;
    Ok(Some(bytes))
}

/// Whether `bytes` are a failure report: one JSON object with the `failure` the protocol reserves.
fn is_failure_report(bytes: &[u8]) -> bool {
    serde_json::from_slice::<Value>(bytes).is_ok_and(|document| document.get("failure").is_some())
}

/// Whether `bytes` are exactly one JSON document, surrounded by nothing but whitespace.
fn one_document(bytes: &[u8]) -> Result<()> {
    serde_json::from_slice::<serde::de::IgnoredAny>(bytes).map(|_| ()).map_err(|error| {
        anyhow!(
            "The extractor's result is truncated or invalid JSON at byte {}",
            offset(bytes, &error)
        )
    })
}

/// The byte of `bytes` where `error` was found, from its line and column, both counted in bytes from 1; a document cut
/// short is found at its end.
fn offset(bytes: &[u8], error: &serde_json::Error) -> usize {
    if error.is_eof() {
        return bytes.len();
    }
    let line_start = bytes
        .iter()
        .enumerate()
        .filter(|(_, byte)| **byte == b'\n')
        .nth(error.line().saturating_sub(2))
        .map_or(0, |(at, _)| if error.line() > 1 { at + 1 } else { 0 });
    (line_start + error.column().saturating_sub(1)).min(bytes.len())
}

/// Where the result's directory is, for a mount: the host's path, which must not hold a comma.
pub(super) fn mount_source(directory: &Path) -> Result<&str> {
    let text = directory
        .to_str()
        .ok_or_else(|| anyhow!("The result directory's path is not UTF-8"))?;
    anyhow::ensure!(!text.contains(','), "The result directory's path must not contain a comma");
    Ok(text)
}

/// The path `directory`'s result has in it.
#[cfg(test)]
fn file_in(directory: &Path) -> std::path::PathBuf {
    directory.join(NAME)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXTRACTION: &str = r#"{"protocolVersion":0,"entities":[],"relationships":[]}"#;

    fn read_text(directory: &Path, max_bytes: u64) -> std::result::Result<Option<String>, String> {
        read(directory, max_bytes)
            .map(|bytes| bytes.map(|bytes| String::from_utf8(bytes).unwrap()))
            .map_err(|error| error.to_string())
    }

    #[test]
    fn a_published_result_is_read_whole_and_nothing_published_is_none() {
        let directory = tempfile::tempdir().unwrap();
        assert_eq!(read_text(directory.path(), 1000), Ok(None));
        fs::write(file_in(directory.path()), format!(" {EXTRACTION}\n")).unwrap();
        assert_eq!(read_text(directory.path(), 1000), Ok(Some(format!(" {EXTRACTION}\n"))));
    }

    #[test]
    fn a_temporary_file_never_renamed_is_an_incomplete_result() {
        let directory = tempfile::tempdir().unwrap();
        fs::write(directory.path().join(TEMPORARY), &EXTRACTION[..10]).unwrap();
        let error = read_text(directory.path(), 1000).unwrap_err();
        assert!(error.contains("left an incomplete result"), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_or_a_directory_is_never_a_result() {
        let directory = tempfile::tempdir().unwrap();
        let elsewhere = directory.path().join("elsewhere.json");
        fs::write(&elsewhere, EXTRACTION).unwrap();
        std::os::unix::fs::symlink(&elsewhere, file_in(directory.path())).unwrap();
        let error = read_text(directory.path(), 1000).unwrap_err();
        assert!(error.contains("is a link"), "{error}");
        fs::remove_file(file_in(directory.path())).unwrap();
        fs::create_dir(file_in(directory.path())).unwrap();
        let error = read_text(directory.path(), 1000).unwrap_err();
        assert!(error.contains("not a regular file"), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn a_fifo_is_not_a_regular_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = std::ffi::CString::new(file_in(directory.path()).to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
        let error = read_text(directory.path(), 1000).unwrap_err();
        assert!(error.contains("not a regular file"), "{error}");
    }

    #[test]
    fn a_result_over_its_bound_says_how_large_it_is() {
        let directory = tempfile::tempdir().unwrap();
        fs::write(file_in(directory.path()), EXTRACTION).unwrap();
        let bound = EXTRACTION.len() as u64 - 1;
        let error = read_text(directory.path(), bound).unwrap_err();
        assert_eq!(
            error,
            format!(
                "The extractor's result exceeds execution.maxOutputBytes ({bound} bytes): it is {} bytes",
                EXTRACTION.len()
            )
        );
        assert!(read_text(directory.path(), bound + 1).is_ok());
    }

    #[test]
    fn a_failure_report_may_be_larger_than_an_extraction_may_within_its_own_bound() {
        let directory = tempfile::tempdir().unwrap();
        let report = r#"{"protocolVersion":0,"failure":{"summary":"The extraction is 120 bytes, more than the 20 the runner reads"}}"#;
        fs::write(file_in(directory.path()), report).unwrap();
        assert_eq!(read_text(directory.path(), 20), Ok(Some(report.to_owned())));
        // Past its own bound, it is too large too.
        let summary = "x".repeat(super::super::constants::MAX_FAILURE_REPORT_BYTES as usize);
        fs::write(file_in(directory.path()), format!(r#"{{"failure":{{"summary":"{summary}"}}}}"#)).unwrap();
        assert!(
            read_text(directory.path(), 20)
                .unwrap_err()
                .contains("exceeds execution.maxOutputBytes (20 bytes)")
        );
    }

    #[test]
    fn a_result_that_is_not_one_json_document_names_the_byte() {
        let directory = tempfile::tempdir().unwrap();
        for (written, at) in [
            (&EXTRACTION[..20], 20),
            ("", 0),
            ("   ", 3),
            ("{\"a\":}", 5),
            (&format!("{EXTRACTION}\n{EXTRACTION}") as &str, EXTRACTION.len() + 1),
            (&format!("{EXTRACTION} x") as &str, EXTRACTION.len() + 1),
        ] {
            fs::write(file_in(directory.path()), written).unwrap();
            let error = read_text(directory.path(), 1000).unwrap_err();
            assert_eq!(
                error,
                format!("The extractor's result is truncated or invalid JSON at byte {at}"),
                "{written:?}"
            );
        }
    }

    #[test]
    fn the_directory_is_private_and_removed_with_its_result() {
        let parent = tempfile::tempdir().unwrap();
        let result = ResultFile::new(parent.path(), 10).unwrap();
        let directory = result.directory().to_owned();
        assert!(directory.starts_with(parent.path()) && directory.is_dir());
        assert_eq!(fs::read_dir(&directory).unwrap().count(), 0);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&directory).unwrap().permissions().mode() & 0o777, 0o700);
        }
        assert_eq!(result.on_host()["file"], directory.join(NAME).to_string_lossy().as_ref());
        assert_eq!(
            result.in_container(),
            serde_json::json!({"file": "/result/extraction.json", "maxBytes": 10})
        );
        fs::write(directory.join(NAME), EXTRACTION).unwrap();
        drop(result);
        assert!(!directory.exists());
    }
}
