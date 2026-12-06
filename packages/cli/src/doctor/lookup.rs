//! Finding a program as a shell or a process launch would, without running it.

use std::path::{Path, PathBuf};

/// `program` resolved like a shell would, without running it: a path in the
/// checkout, or the first match on `PATH`.
pub(super) fn find_program(root: &Path, program: &str) -> Option<PathBuf> {
    search(root, program, Path::is_file)
}

/// `program` resolved as a process starts it: like [`find_program`], but only a file it may execute (on Unix, one with
/// an execute bit set), as a launch skips any other on `PATH` and fails on a path to one.
pub(super) fn find_executable(root: &Path, program: &str) -> Option<PathBuf> {
    search(root, program, executable)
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

/// `program`, as a path from `root` or a name on `PATH`, where `accept` takes it.
fn search(root: &Path, program: &str, accept: fn(&Path) -> bool) -> Option<PathBuf> {
    if program.contains('/') || program.contains('\\') {
        let path = root.join(program);
        return accept(&path).then_some(path);
    }
    let path = std::env::var_os("PATH")?;
    let extensions: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.CMD;.BAT".into())
            .split(';')
            .map(str::to_owned)
            .chain([String::new()])
            .collect()
    } else {
        vec![String::new()]
    };
    std::env::split_paths(&path).find_map(|directory| {
        // A relative entry, an empty one included, is from where the program starts.
        let directory = if directory.is_relative() { root.join(directory) } else { directory };
        extensions.iter().find_map(|extension| {
            let candidate = directory.join(format!("{program}{extension}"));
            accept(&candidate).then_some(candidate)
        })
    })
}
