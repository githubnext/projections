//! Where a process's program is found.

use std::path::{Path, PathBuf};

/// `program` as found from `cwd`, where it runs: a relative path with a directory in it (`.venv/bin/python`) is joined to
/// `cwd`, since Windows would otherwise look for it from this process's directory. Any other is unchanged.
pub(super) fn found_from(cwd: &Path, program: &str) -> PathBuf {
    let path = Path::new(program);
    if cwd.is_absolute() && path.is_relative() && has_directory(program) {
        cwd.join(path)
    } else {
        path.to_path_buf()
    }
}

/// Whether `program` names a path with a directory in it, by this platform's separators (`.venv/bin/python`, or
/// `.venv\Scripts\python.exe` on Windows): one found from where it runs, not on `PATH`.
pub(in crate::runtime) fn has_directory(program: &str) -> bool {
    program.chars().any(std::path::is_separator)
}
