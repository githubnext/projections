//! Finding a program as a shell or a process launch would, without running it, and asking one found that way what it
//! reports about itself.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The name a fresh directory a program is asked from (`dotnet --list-sdks`, `go env GOVERSION`) starts with.
pub(super) const PROBE_PREFIX: &str = "projections-probe-";

/// How long a program asked what it reports about itself (`dotnet --list-sdks`, `go env GOVERSION`) may take.
const ASK_LIMIT: Duration = Duration::from_secs(10);

/// What `command` prints on stdout when it exits successfully within [`ASK_LIMIT`]; `None` when it can't start, fails
/// or runs past it, and is killed, or is a batch file, which doctor and explore never run to ask
/// ([`crate::runtime::runs_as_batch`]).
pub(super) fn asked(command: &mut Command) -> Option<String> {
    if crate::runtime::runs_as_batch(&command.get_program().to_string_lossy()) {
        return None;
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < ASK_LIMIT => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let mut output = String::new();
    child.stdout.take()?.read_to_string(&mut output).ok()?;
    status.success().then_some(output)
}

/// The file a command (a custom extractor, a renderer build) would start for `program`, without running it: a path from
/// `directory`, or a name as the run finds it on `PATH` ([`crate::runtime::found_on`]).
pub(super) fn find(directory: &Path, program: &str) -> Option<PathBuf> {
    find_on(directory, program, std::env::var_os("PATH").as_deref())
}

/// [`find`] on the search path `path`, if any. A name runs as written or is found on it as the SDK's tool runner
/// decides ([`projections_extractor_sdk::programs::runs_as_written`]), so doctor checks what the extraction starts; a
/// path is found without a search path, and a name isn't.
fn find_on(directory: &Path, program: &str, path: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    if projections_extractor_sdk::programs::runs_as_written(program, cfg!(windows)) {
        let path = directory.join(program);
        return path.is_file().then_some(path);
    }
    crate::runtime::found_on(program, path?)
}

/// A bare `name` on the search path `path` as a built-in extractor's own runtime starts it: on Windows, Rust's `Command`
/// finds a bare name only as an `.exe`, so only `<name>.exe` counts there, not a `.com` or a batch file the runner's own
/// search would take first ([`crate::runtime::found_on`]). A name with a directory or an extension is looked for as it
/// is.
pub(super) fn built_in_program(name: &str, path: &std::ffi::OsStr) -> Option<PathBuf> {
    let name = if cfg!(windows) && crate::runtime::is_bare(name) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    crate::runtime::found_on(&name, path)
}

/// Whether `path` is a file this process may start.
pub(super) fn executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

#[cfg(test)]
mod tests {
    /// A name with a `\\` is a path on Windows alone: elsewhere it's a file name the extraction finds on `PATH`, and so
    /// does doctor.
    #[cfg(unix)]
    #[test]
    fn a_name_is_a_path_or_found_on_path_as_the_extraction_decides() {
        let scratch = tempfile::tempdir().unwrap();
        let (project, machine) = (scratch.path().join("project"), scratch.path().join("machine"));
        std::fs::create_dir_all(project.join("sub")).unwrap();
        std::fs::create_dir_all(&machine).unwrap();
        for file in [machine.join("tool\\x"), project.join("sub").join("tool")] {
            crate::test_support::write_executable(&file, "#!/bin/sh\n");
        }
        let path = Some(machine.as_os_str());
        assert_eq!(super::find_on(&project, "tool\\x", path), Some(machine.join("tool\\x")));
        assert_eq!(super::find_on(&project, "sub/tool", path), Some(project.join("sub").join("tool")));
        // Without a search path, a path is still found, and a name isn't.
        assert_eq!(super::find_on(&project, "sub/tool", None), Some(project.join("sub").join("tool")));
        assert_eq!(super::find_on(&project, "tool\\x", None), None);
    }

    #[cfg(windows)]
    #[test]
    fn a_built_in_programs_bare_name_is_found_only_as_the_exe_it_starts() {
        let scratch = tempfile::tempdir().unwrap();
        let (first, second) = (scratch.path().join("first"), scratch.path().join("second"));
        for directory in [&first, &second] {
            std::fs::create_dir_all(directory).unwrap();
        }
        // The runner's own search would take `dotnet.com` or `dotnet.cmd` first; the extractor starts `dotnet.exe`.
        std::fs::write(first.join("dotnet.com"), "").unwrap();
        std::fs::write(first.join("dotnet.cmd"), "").unwrap();
        std::fs::write(second.join("dotnet.exe"), "").unwrap();
        let path = std::env::join_paths([&first, &second]).unwrap();
        assert_eq!(super::built_in_program("dotnet", &path), Some(second.join("dotnet.exe")));
    }
}
