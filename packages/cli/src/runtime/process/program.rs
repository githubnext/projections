//! Where a process's program is found.

use std::path::{Path, PathBuf};

/// `program` as found from `cwd`, where it runs: a relative path with a directory in it (`.venv/bin/python`) is joined to
/// `cwd`, since Windows would otherwise look for it from this process's directory. Any other is unchanged.
pub(super) fn found_from(cwd: &Path, program: &str) -> PathBuf {
    let path = Path::new(program);
    if cwd.is_absolute() && path.is_relative() && program.chars().any(std::path::is_separator) {
        cwd.join(path)
    } else {
        path.to_path_buf()
    }
}
