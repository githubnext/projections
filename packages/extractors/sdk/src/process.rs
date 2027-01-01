//! Runs a tool as a child of the extractor process.
//!
//! The runner supervises the extractor's whole process tree (a process group on
//! Unix, a Job Object on Windows) and bounds it by the definition's
//! `execution.timeoutMs`, so tools stay in the extractor's group: the runner's
//! timeout and cancellation stop them with the extractor.

use anyhow::{Context, Result, anyhow, ensure};
use projections_engine::messages::Message;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;
use std::process::Stdio;
use std::thread;

pub(crate) mod ending;
mod lookup;
mod output_limit;

pub(crate) use lookup::Lookup;

pub use output_limit::TooMuchOutput;

/// Captured output of a completed tool process.
#[derive(Debug)]
pub struct Output {
    pub stdout: String,
    pub stderr: String,
}

pub use crate::contract::{DEFAULT_STDOUT, MAX_STDERR, MAX_STDOUT};

// The most a tool may write to stdout is the Engine's extraction limit.
const _: () = assert!(MAX_STDOUT == projections_engine::MAX_EXTRACTION_BYTES);

/// What precedes the kept end of a longer stderr.
const OMITTED: &str = "[earlier output omitted]\n";

/// A tool that failed, with what it wrote.
#[derive(Debug)]
pub struct Failure {
    pub message: String,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    /// `message` as the SDKs' messages (`sdk.tool-exited`), when it is the SDK's own words for how the tool ended, as
    /// its runner says it; empty for any other message.
    pub words: Vec<crate::StructuredMessage>,
}

/// How much of a failed tool's output its message keeps, in bytes: with the
/// extractor's context around it, it stays inside the 4,096 characters of an
/// extractor's stderr that the runner shows.
const SHOWN: usize = 3 * 1024;

impl Failure {
    /// What the tool said about its failure: the end of its stderr or, for a
    /// tool that reports errors on stdout as Maven and `dotnet restore` do, of
    /// its stdout. A tool says why it failed last, after its warnings. The
    /// credentials of its URLs are removed before it is cut, which could keep a
    /// password without the `scheme://` that marks it as one.
    pub fn said(&self) -> String {
        let stderr = String::from_utf8_lossy(&self.stderr);
        let said = if stderr.trim().is_empty() {
            String::from_utf8_lossy(&self.stdout)
        } else {
            stderr
        };
        let said = crate::redaction::without_credentials(said.trim_start_matches(['\n', '\r']));
        end(&said, SHOWN)
    }
}

/// The last `maximum` bytes of `text`, from the start of a line where one
/// begins within them, after a marker when anything was left out.
pub(crate) fn end(text: &str, maximum: usize) -> String {
    if text.len() <= maximum {
        return text.to_owned();
    }
    let mut start = text.len() - maximum;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    let mut kept = &text[start..];
    if !text[..start].ends_with('\n')
        && let Some(newline) = kept.find('\n').filter(|newline| newline + 1 < kept.len())
    {
        kept = &kept[newline + 1..];
    }
    format!("{OMITTED}{kept}")
}

impl std::fmt::Display for Failure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.message, self.said())
    }
}

impl std::error::Error for Failure {}

/// A tool that couldn't start, as its argv names it: its error says which, never what it was given.
#[derive(Debug)]
pub(crate) struct NotStarted {
    tool: String,
    error: std::io::Error,
}

impl NotStarted {
    fn message(&self) -> Message {
        Message::new(crate::words::TOOL_NOT_STARTED).arg("tool", self.tool.as_str())
    }
}

impl std::fmt::Display for NotStarted {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&crate::words::english(&self.message()))
    }
}

impl std::error::Error for NotStarted {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

/// A tool whose stdout isn't UTF-8.
#[derive(Debug)]
pub(crate) struct NotUtf8;

impl NotUtf8 {
    fn message() -> Message {
        Message::new(crate::words::TOOL_STDOUT_NOT_UTF8)
    }
}

impl std::fmt::Display for NotUtf8 {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&crate::words::english(&Self::message()))
    }
}

impl std::error::Error for NotUtf8 {}

/// What a summary says of `cause` when it is a tool's error from the SDK's runner ([`Failure`], [`TooMuchOutput`],
/// [`NotStarted`], [`NotUtf8`]): only the SDK's own words for which tool and how, and those words as the SDKs'
/// messages (none for a [`Failure`] whose message isn't the runner's).
pub(crate) fn tool_said(cause: &(dyn std::error::Error + 'static)) -> Option<(String, Vec<crate::StructuredMessage>)> {
    if let Some(failure) = cause.downcast_ref::<Failure>() {
        return Some((failure.message.clone(), failure.words.clone()));
    }
    let message = if let Some(over) = cause.downcast_ref::<TooMuchOutput>() {
        over.message()
    } else if let Some(unstarted) = cause.downcast_ref::<NotStarted>() {
        unstarted.message()
    } else if cause.is::<NotUtf8>() {
        NotUtf8::message()
    } else {
        return None;
    };
    Some((crate::words::english(&message), vec![(&message).into()]))
}

/// Runs `argv` without a shell in `cwd` with exactly `environment`, writing
/// `stdin` to it. Stdout is bounded to [`MAX_STDOUT`]: exceeding it, a nonzero
/// exit or non-UTF-8 stdout fails. Only the last [`MAX_STDERR`] bytes of stderr
/// are kept, however much the tool writes.
#[deprecated(
    since = "0.17.0",
    note = "Run a tool with `Context::tool`, which starts it through the SDK's one recorded place, or in a test's `Context::with_tools` with `testing::run_tool` (deprecations: rust-sdk-spawn)"
)]
pub fn spawn(argv: &[String], cwd: &Path, stdin: Option<&str>, environment: &BTreeMap<String, String>) -> Result<Output> {
    bounded(argv, cwd, stdin, environment, MAX_STDOUT, None)
}

/// [`spawn`] with stdout bounded to `limit` bytes (at most [`MAX_STDOUT`]). A
/// tool that writes more fails with [`TooMuchOutput`], saying how much it
/// wrote: the rest is read, but not kept, up to [`MAX_STDOUT`].
#[deprecated(
    since = "0.17.0",
    note = "Run a tool with `Context::tool`, which starts it through the SDK's one recorded place, or in a test's `Context::with_tools` with `testing::run_tool` (deprecations: rust-sdk-spawn)"
)]
pub fn spawn_bounded(
    argv: &[String],
    cwd: &Path,
    stdin: Option<&str>,
    environment: &BTreeMap<String, String>,
    limit: usize,
) -> Result<Output> {
    bounded(argv, cwd, stdin, environment, limit, None)
}

/// Runs `argv` as its program names it, as the deprecated [`spawn_bounded`] does, for `purpose`.
pub(crate) fn bounded(
    argv: &[String],
    cwd: &Path,
    stdin: Option<&str>,
    environment: &BTreeMap<String, String>,
    limit: usize,
    purpose: Option<&str>,
) -> Result<Output> {
    let program = argv.first().map(String::as_str).unwrap_or_default();
    spawn_as(std::ffi::OsStr::new(program), argv, cwd, stdin, environment, limit, purpose)
}

/// [`bounded`], starting the file `program` for `argv`'s program, which is still the one a failure names, through
/// [`crate::launch`], which records it.
fn spawn_as(
    program: &std::ffi::OsStr,
    argv: &[String],
    cwd: &Path,
    stdin: Option<&str>,
    environment: &BTreeMap<String, String>,
    limit: usize,
    purpose: Option<&str>,
) -> Result<Output> {
    let limit = limit.min(MAX_STDOUT);
    ensure!(
        !argv.is_empty() && !argv[0].is_empty() && argv.iter().all(|part| !part.contains('\0')),
        "Extractor command must be a nonempty argv without NULs"
    );
    let (mut child, start) = crate::launch::launch(program, purpose)
        .args(&argv[1..])
        .current_dir(cwd)
        .env_clear()
        .envs(environment)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| NotStarted {
            tool: argv[0].clone(),
            error,
        })?;
    let mut input = child.stdin.take().context("Missing child stdin")?;
    let bytes = stdin.unwrap_or_default().as_bytes().to_vec();
    let writer = thread::spawn(move || input.write_all(&bytes));
    let stdout = child.stdout.take().context("Missing child stdout")?;
    // What the tool wrote, kept up to `limit`, and how much: counted past it up to the ceiling.
    let stdout = thread::spawn(move || -> (Vec<u8>, usize) {
        let mut output = Vec::new();
        let mut written = 0;
        let mut buffer = [0; 8192];
        let mut pipe = stdout;
        loop {
            match pipe.read(&mut buffer) {
                Ok(0) | Err(_) => return (output, written),
                Ok(count) => {
                    written += count;
                    if written > MAX_STDOUT {
                        return (output, written);
                    }
                    if written <= limit {
                        output.extend_from_slice(&buffer[..count]);
                    }
                }
            }
        }
    });
    let stderr = child.stderr.take().context("Missing child stderr")?;
    let stderr = thread::spawn(move || tail(stderr, MAX_STDERR));
    let (output, written) = stdout.join().map_err(|_| anyhow!("Output reader panicked"))?;
    if written > MAX_STDOUT {
        // The reader stopped early; stop the tool rather than wait on a full pipe.
        let _ = child.kill();
    }
    let diagnostic = stderr.join().map_err(|_| anyhow!("Diagnostic reader panicked"))?;
    let status = child.wait()?;
    if written > MAX_STDOUT {
        start.stopped();
    } else {
        start.ended(status);
    }
    let input = writer.join().map_err(|_| anyhow!("Input writer panicked"))?;
    if written > limit {
        return Err(TooMuchOutput {
            tool: argv[0].clone(),
            limit,
            written: (written <= MAX_STDOUT).then_some(written),
            extraction_limit: None,
        }
        .into());
    }
    let mut failure = None;
    if let Err(error) = input
        && error.kind() != std::io::ErrorKind::BrokenPipe
    {
        failure.get_or_insert((error.to_string(), Vec::new()));
    }
    if !status.success() {
        failure.get_or_insert_with(|| ending::said(&argv[0], status));
    }
    if let Some((message, words)) = failure {
        return Err(Failure {
            message,
            stdout: output,
            stderr: diagnostic,
            words,
        }
        .into());
    }
    let stderr = String::from_utf8_lossy(&diagnostic).into_owned();
    match String::from_utf8(output) {
        Ok(stdout) => Ok(Output { stdout, stderr }),
        Err(_) => Err(NotUtf8.into()),
    }
}

/// Runs `invocation` as a child process, bounded as it says, its program found as `lookup` finds it.
pub(crate) fn run_invocation(invocation: &crate::Invocation<'_>, lookup: &Lookup) -> Result<Output> {
    let crate::Invocation {
        argv,
        cwd,
        stdin,
        environment,
        max_stdout,
        purpose,
    } = invocation;
    let program = argv.first().map(String::as_str).unwrap_or_default();
    let found = lookup.find(program, cwd, environment).map_err(|error| {
        crate::launch::not_started(program, *purpose, cwd, &error.to_string());
        NotStarted {
            tool: program.to_owned(),
            error,
        }
    })?;
    let environment = with_overrides(environment, found.environment, cfg!(windows));
    spawn_as(found.program.as_os_str(), argv, cwd, *stdin, &environment, *max_stdout, *purpose)
}

/// `environment` with `overrides` in place of the variables they name: on `windows`, whose variable names ignore case,
/// every spelling of one (`Path` for `PATH`) is dropped first, since a child takes the last spelling it is given and
/// would otherwise see the one replaced.
pub(crate) fn with_overrides(
    environment: &BTreeMap<String, String>,
    overrides: Vec<(String, String)>,
    windows: bool,
) -> BTreeMap<String, String> {
    let mut merged = environment.clone();
    for (name, value) in overrides {
        merged.retain(|existing, _| !(windows && existing.eq_ignore_ascii_case(&name)));
        merged.insert(name, value);
    }
    merged
}

/// `error` from running `tool`, in context. A tool that ran and failed said
/// why, or wrote more than the extraction may read ([`crate::TooMuchOutput`]
/// says which setting raises that); installing it is advice only for one that
/// didn't start.
pub fn tool_failure(tool: &str, error: anyhow::Error) -> anyhow::Error {
    let started = !error.chain().any(|cause| {
        cause
            .downcast_ref::<std::io::Error>()
            .is_some_and(|error| matches!(error.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied))
    });
    if started {
        error.context(format!("Extractor tool {tool} failed"))
    } else {
        error.context(format!(
            "Extractor tool {tool} failed; install the selected ecosystem's required tool explicitly"
        ))
    }
}

/// Everything `pipe` writes until it closes, keeping only the last `maximum` bytes, from a boundary ([`from_a_boundary`])
/// when the cut falls inside a line.
fn tail(mut pipe: impl Read, maximum: usize) -> Vec<u8> {
    let mut kept = Vec::new();
    // The last byte cut off, once anything is.
    let mut cut: Option<u8> = None;
    let mut buffer = [0; 8192];
    loop {
        match pipe.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(count) => {
                kept.extend_from_slice(&buffer[..count]);
                if kept.len() > maximum {
                    cut = kept.drain(..kept.len() - maximum).next_back().or(cut);
                }
            }
        }
    }
    let Some(last) = cut else {
        return kept;
    };
    let mut marked = OMITTED.as_bytes().to_vec();
    marked.extend_from_slice(from_a_boundary(&kept, last == b'\n'));
    marked
}

/// `kept`, the end of a longer output: whole when it begins a line (`at_line_start`), else from the line after the
/// first newline in it or, when none follows, after its first whitespace, so it never begins inside a word whose start
/// was cut off, such as a URL's userinfo without the `scheme://` that marks it as one. With nothing after either (no
/// whitespace, or only a final newline), none of it is kept: all of it is that word.
fn from_a_boundary(kept: &[u8], at_line_start: bool) -> &[u8] {
    if at_line_start {
        return kept;
    }
    let after = |at: Option<usize>| at.filter(|at| at + 1 < kept.len()).map(|at| at + 1);
    let start = after(kept.iter().position(|byte| *byte == b'\n'))
        .or_else(|| after(kept.iter().position(u8::is_ascii_whitespace)))
        .unwrap_or(kept.len());
    &kept[start..]
}

#[cfg(test)]
mod tests;
