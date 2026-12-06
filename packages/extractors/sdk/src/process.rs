//! Runs a tool as a child of the extractor process.
//!
//! The runner supervises the extractor's whole process tree (a process group on
//! Unix, a Job Object on Windows) and bounds it by the definition's
//! `execution.timeoutMs`, so tools stay in the extractor's group: the runner's
//! timeout and cancellation stop them with the extractor.

use anyhow::{Context, Result, anyhow, bail, ensure};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;

/// Captured output of a completed tool process.
#[derive(Debug)]
pub struct Output {
    pub stdout: String,
    pub stderr: String,
}

/// The most stdout a tool may write: the extraction limit.
pub const MAX_STDOUT: usize = 128 * 1024 * 1024;
/// How much of a tool's stderr is kept: its end, as a build's warnings can run far longer.
pub const MAX_STDERR: usize = 64 * 1024;

/// What precedes the kept end of a longer stderr.
const OMITTED: &str = "[earlier output omitted]\n";

/// A tool that failed, with what it wrote.
#[derive(Debug)]
pub struct Failure {
    pub message: String,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// How much of a failed tool's output its message keeps, in bytes: with the
/// extractor's context around it, it stays inside the 4,096 characters of an
/// extractor's stderr that the runner shows.
const SHOWN: usize = 3 * 1024;

impl Failure {
    /// What the tool said about its failure: the end of its stderr or, for a
    /// tool that reports errors on stdout as Maven and `dotnet restore` do, of
    /// its stdout. A tool says why it failed last, after its warnings.
    pub fn said(&self) -> String {
        let stderr = String::from_utf8_lossy(&self.stderr);
        let said = if stderr.trim().is_empty() {
            String::from_utf8_lossy(&self.stdout)
        } else {
            stderr
        };
        end(said.trim_start_matches(['\n', '\r']), SHOWN)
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

/// Runs `argv` without a shell in `cwd` with exactly `environment`, writing
/// `stdin` to it. Stdout is bounded to [`MAX_STDOUT`]: exceeding it, a nonzero
/// exit or non-UTF-8 stdout fails. Only the last [`MAX_STDERR`] bytes of stderr
/// are kept, however much the tool writes.
pub fn spawn(argv: &[String], cwd: &Path, stdin: Option<&str>, environment: &BTreeMap<String, String>) -> Result<Output> {
    ensure!(
        !argv.is_empty() && !argv[0].is_empty() && argv.iter().all(|part| !part.contains('\0')),
        "Extractor command must be a nonempty argv without NULs"
    );
    let mut child = Command::new(&argv[0])
        .args(&argv[1..])
        .current_dir(cwd)
        .env_clear()
        .envs(environment)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("Could not start {}", argv[0]))?;
    let mut input = child.stdin.take().context("Missing child stdin")?;
    let bytes = stdin.unwrap_or_default().as_bytes().to_vec();
    let writer = thread::spawn(move || input.write_all(&bytes));
    let stdout = child.stdout.take().context("Missing child stdout")?;
    let stdout = thread::spawn(move || -> (Vec<u8>, bool) {
        let mut output = Vec::new();
        let mut buffer = [0; 8192];
        let mut pipe = stdout;
        loop {
            match pipe.read(&mut buffer) {
                Ok(0) | Err(_) => return (output, false),
                Ok(count) if output.len() + count > MAX_STDOUT => return (output, true),
                Ok(count) => output.extend_from_slice(&buffer[..count]),
            }
        }
    });
    let stderr = child.stderr.take().context("Missing child stderr")?;
    let stderr = thread::spawn(move || tail(stderr, MAX_STDERR));
    let (output, stdout_overflow) = stdout.join().map_err(|_| anyhow!("Output reader panicked"))?;
    let mut failure = None;
    if stdout_overflow {
        // The reader stopped early; stop the tool rather than wait on a full pipe.
        let _ = child.kill();
        failure = Some(format!(
            "{} wrote more than {MAX_STDOUT} bytes to stdout, the most an extraction may read",
            argv[0]
        ));
    }
    let diagnostic = stderr.join().map_err(|_| anyhow!("Diagnostic reader panicked"))?;
    let status = child.wait()?;
    if let Err(error) = writer.join().map_err(|_| anyhow!("Input writer panicked"))?
        && error.kind() != std::io::ErrorKind::BrokenPipe
    {
        failure.get_or_insert(error.to_string());
    }
    if !status.success() {
        failure.get_or_insert(format!("{} exited with {status}", argv[0]));
    }
    if let Some(message) = failure {
        return Err(Failure {
            message,
            stdout: output,
            stderr: diagnostic,
        }
        .into());
    }
    let stderr = String::from_utf8_lossy(&diagnostic).into_owned();
    match String::from_utf8(output) {
        Ok(stdout) => Ok(Output { stdout, stderr }),
        Err(_) => bail!("Extractor tool stdout is not UTF-8"),
    }
}

/// Everything `pipe` writes until it closes, keeping only the last `maximum` bytes.
fn tail(mut pipe: impl Read, maximum: usize) -> Vec<u8> {
    let mut kept = Vec::new();
    let mut cut = false;
    let mut buffer = [0; 8192];
    loop {
        match pipe.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(count) => {
                kept.extend_from_slice(&buffer[..count]);
                if kept.len() > maximum {
                    kept.drain(..kept.len() - maximum);
                    cut = true;
                }
            }
        }
    }
    if cut {
        let mut marked = OMITTED.as_bytes().to_vec();
        marked.extend(kept);
        return marked;
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::Failure;

    #[test]
    fn a_long_stderr_keeps_its_end() {
        let written = format!("{}error: the last line\n", "warning: deprecated\n".repeat(20_000));
        let kept = String::from_utf8(super::tail(written.as_bytes(), super::MAX_STDERR)).unwrap();
        assert!(kept.starts_with(super::OMITTED), "{}", &kept[..80]);
        assert!(kept.ends_with("error: the last line\n"));
        assert_eq!(kept.len(), super::OMITTED.len() + super::MAX_STDERR);
        assert_eq!(super::tail(&b"short"[..], super::MAX_STDERR), b"short");
    }

    #[cfg(unix)]
    #[test]
    fn a_tool_that_writes_a_long_stderr_runs_to_the_end() {
        let script = "i=0; while [ $i -lt 4000 ]; do echo 'warning: a long line of build output'; i=$((i+1)); done >&2; echo done";
        let argv = ["/bin/sh", "-c", script].map(str::to_owned);
        let output = super::spawn(&argv, std::path::Path::new("/"), None, &Default::default()).unwrap();
        assert_eq!(output.stdout, "done\n");
        assert!(output.stderr.starts_with(super::OMITTED));
    }

    fn failure(stdout: &str, stderr: &str) -> String {
        Failure {
            message: "mvnw exited with exit status: 1".into(),
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.as_bytes().to_vec(),
        }
        .to_string()
    }

    #[test]
    fn a_failure_says_what_the_tool_said_on_stderr_else_stdout() {
        assert_eq!(
            failure("progress\n", "error: no JDK\n"),
            "mvnw exited with exit status: 1: error: no JDK\n"
        );
        // Maven and `dotnet restore` report errors on stdout.
        assert_eq!(
            failure("[ERROR] Failed to execute goal\n", " \n"),
            "mvnw exited with exit status: 1: [ERROR] Failed to execute goal\n"
        );
        let long = format!(
            "{}App.csproj : error NU1301: Unable to load the service index\n",
            "  Determining projects to restore...\n".repeat(1_000)
        );
        let said = failure(&long, "");
        assert!(
            said.starts_with("mvnw exited with exit status: 1: [earlier output omitted]\n  Determining"),
            "{said}"
        );
        assert!(said.ends_with("App.csproj : error NU1301: Unable to load the service index\n"));
        assert!(said.len() < 3200, "{said}");
    }

    #[test]
    fn the_end_of_a_long_text_starts_at_a_line() {
        assert_eq!(super::end("short", 10), "short");
        assert_eq!(super::end("one\ntwo\nthree\n", 8), "[earlier output omitted]\nthree\n");
        assert_eq!(super::end("one\ntwo\n", 4), "[earlier output omitted]\ntwo\n");
        // A last line longer than the limit is cut; a character never is.
        assert_eq!(super::end("ééé", 3), "[earlier output omitted]\né");
    }

    #[cfg(unix)]
    #[test]
    fn a_failure_after_a_long_stderr_shows_its_error() {
        let script = "i=0; while [ $i -lt 4000 ]; do echo 'warning: a long line of build output'; i=$((i+1)); done >&2; echo 'error: the last line' >&2; exit 1";
        let argv = ["/bin/sh", "-c", script].map(str::to_owned);
        let error = super::spawn(&argv, std::path::Path::new("/"), None, &Default::default()).unwrap_err();
        let error = error.context("Extractor tool /bin/sh failed");
        let shown = format!("{error:#}");
        assert!(
            shown.ends_with("warning: a long line of build output\nerror: the last line\n"),
            "{shown}"
        );
        // The runner shows the first 4,096 characters of an extractor's stderr, its error first.
        assert!(shown.chars().count() < 4096 - 512, "{}", shown.len());
    }

    #[cfg(unix)]
    #[test]
    fn diagnostics_keep_the_latest() {
        let request = serde_json::json!({
            "protocolVersion": 0,
            "projection": {"id": "t", "definition": {"id": "t", "extractor": "t"}},
            "repository": {"root": "/", "revision": {"kind": "working-tree", "ref": "working-tree", "commit": "0".repeat(40), "dirty": false}},
            "capabilities": {"trusted": true, "network": false}
        });
        let cx = crate::Context::new("t", request).unwrap();
        cx.diagnose("an early note");
        let argv = [
            "/bin/sh",
            "-c",
            "i=0; while [ $i -lt 2000 ]; do echo 'warning: a long line of build output' >&2; i=$((i+1)); done",
        ]
        .map(str::to_owned);
        cx.run(std::path::Path::new("/"), &argv, None, &Default::default()).unwrap();
        cx.diagnose("error: the last line");
        let diagnostics = cx.diagnostics();
        assert!(diagnostics.starts_with(super::OMITTED), "{}", &diagnostics[..80]);
        assert!(diagnostics.ends_with("warning: a long line of build output\nerror: the last line\n"));
        assert!(diagnostics.len() <= 32 * 1024 + super::OMITTED.len());
    }
}
