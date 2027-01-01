//! Finding a program as a shell or a process launch would, without running it, and asking one found that way what it
//! reports about itself.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use crate::runtime::Launch;
use std::time::{Duration, Instant};

/// How long a program asked what it reports about itself (`dotnet --list-sdks`, `go env GOVERSION`) may take.
const ASK_LIMIT: Duration = Duration::from_secs(10);

/// What `command` prints on stdout when it exits successfully within [`ASK_LIMIT`]; `None` when it can't start, fails
/// or runs past it, and is killed, or is a batch file, which doctor and explore never run
/// ([`crate::runtime::runs_as_batch`]).
pub(super) fn asked(command: &mut Launch) -> Option<String> {
    if crate::runtime::runs_as_batch(&command.get_program().to_string_lossy()) {
        return None;
    }
    let (mut child, recorded) = command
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
                recorded.timed_out();
                return None;
            }
        }
    };
    recorded.ended(status);
    let mut output = String::new();
    child.stdout.take()?.read_to_string(&mut output).ok()?;
    status.success().then_some(output)
}

/// The file a command that runs only under `--trust` (a custom extractor, a renderer build) would start for `program`,
/// without running it: a path from `directory`, or a name as a trusted run finds it on `PATH`, the checkout's own
/// directories included ([`crate::runtime::trusted`]). Nothing runs, so a report needs no trust to say it.
pub(super) fn find_trusted(directory: &Path, program: &str) -> Option<PathBuf> {
    find_trusted_on(directory, program, std::env::var_os("PATH").as_deref())
}

/// [`find_trusted`] on the search path `path`, if any. A name runs as written or is found on it as the SDK's tool runner
/// decides ([`projections_extractor_sdk::programs::runs_as_written`]), so doctor checks what the extraction starts; a
/// path is found without a search path, and a name isn't.
fn find_trusted_on(directory: &Path, program: &str, path: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    if projections_extractor_sdk::programs::runs_as_written(program, cfg!(windows)) {
        let path = directory.join(program);
        return path.is_file().then_some(path);
    }
    crate::runtime::trusted(program, path?)
}

/// A bare `name` on the search path `path` as a built-in extractor's own runtime starts it, never in the checkout at `root`: on Windows,
/// Rust's `Command` finds a bare name only as an `.exe`, so only `<name>.exe` counts there, not a `.com` or a batch file
/// the runner's own search would take first ([`crate::runtime::spawned`]). A name with a directory or an extension is
/// looked for as it is.
pub(super) fn built_in_program(name: &str, path: &std::ffi::OsStr, root: &Path) -> Option<PathBuf> {
    let name = if cfg!(windows) && crate::runtime::is_bare(name) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    crate::runtime::spawned(&name, path, &[root])
}

/// `program` resolved as a process without `--trust` starts it, never in the checkout at `checkout`, `directory` or a
/// relative directory ([`search`]), and only a file it may execute (on Unix, one with
/// an execute bit set), as a launch skips any other on `PATH` and fails on a path to one. When it isn't found, why, if
/// a run without trust would refuse the path it names ([`projections_extractor_sdk::programs::Refused::Inside`]).
pub(super) fn find_executable(directory: &Path, checkout: &Path, program: &str) -> Result<PathBuf, Option<String>> {
    search(directory, checkout, program, executable)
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

/// `program`, as a path from `root` or a name on `PATH`, where `accept` takes it, as a process the runner starts without
/// `--trust` finds it, on every platform: never in the checkout, `root` or a relative directory. Whether it is a path or a
/// name is as the SDK's tool runner decides ([`projections_extractor_sdk::programs::runs_as_written`]). A path is only the
/// absolute one it names outside them ([`projections_extractor_sdk::programs::named_path`]), and a name is found by its
/// absolute path; on Windows a bare one with its pinned extension order ([`crate::runtime::spawned`]). When it isn't
/// found, why a path inside them, or on Windows one with a drive but no root, is refused.
fn search(root: &Path, checkout: &Path, program: &str, accept: fn(&Path) -> bool) -> Result<PathBuf, Option<String>> {
    use projections_extractor_sdk::programs::{Refused, drive_relative, named_path, runs_as_written};
    if runs_as_written(program, cfg!(windows)) {
        return match named_path(program, root, &[checkout, root]) {
            Ok(path) if accept(&path) => Ok(path),
            Err(Refused::Inside(reason)) => Err(Some(reason)),
            // A drive without its root is refused for what it names, not for a missing file: say so.
            Err(Refused::Unrunnable(reason)) if drive_relative(program, cfg!(windows)) => Err(Some(reason)),
            _ => Err(None),
        };
    }
    std::env::var_os("PATH")
        .and_then(|path| crate::runtime::spawned(program, &path, &[checkout, root]))
        .filter(|found| accept(found))
        .ok_or(None)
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
        assert_eq!(super::find_trusted_on(&project, "tool\\x", path), Some(machine.join("tool\\x")));
        assert_eq!(
            super::find_trusted_on(&project, "sub/tool", path),
            Some(project.join("sub").join("tool"))
        );
        // Without a search path, a path is still found, and a name isn't.
        assert_eq!(
            super::find_trusted_on(&project, "sub/tool", None),
            Some(project.join("sub").join("tool"))
        );
        assert_eq!(super::find_trusted_on(&project, "tool\\x", None), None);
    }

    #[cfg(windows)]
    #[test]
    fn a_built_in_programs_bare_name_is_found_only_as_the_exe_it_starts() {
        let scratch = tempfile::tempdir().unwrap();
        let (first, second, repository) = (
            scratch.path().join("first"),
            scratch.path().join("second"),
            scratch.path().join("repository"),
        );
        for directory in [&first, &second, &repository] {
            std::fs::create_dir_all(directory).unwrap();
        }
        // The runner's own search would take `dotnet.com` or `dotnet.cmd` first; the extractor starts `dotnet.exe`.
        std::fs::write(first.join("dotnet.com"), "").unwrap();
        std::fs::write(first.join("dotnet.cmd"), "").unwrap();
        std::fs::write(second.join("dotnet.exe"), "").unwrap();
        let path = std::env::join_paths([&first, &second]).unwrap();
        assert_eq!(
            super::built_in_program("dotnet", &path, &repository),
            Some(second.join("dotnet.exe"))
        );
    }
}
