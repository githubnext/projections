//! How a process without trust starts a program named by a path rather than found on a search path: only outside the
//! examined repository, by the absolute path checked ([`named_path`]).

use super::admissible;
use std::path::{Path, PathBuf};

/// Why a process without trust doesn't start a program named by a path ([`named_path`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// It is inside one of the excluded directories: a program the examined repository chose.
    Inside(String),
    /// It isn't a file this process may start as it is named, or names one from a place other than where it runs (a
    /// drive without its root on Windows); the reason says what to name instead.
    Unrunnable(String),
}

impl Refused {
    /// Why, in a sentence that names the program as it was given and ends without a full stop: an
    /// [`Refused::Unrunnable`] one with what to name instead.
    pub fn reason(&self) -> &str {
        match self {
            Refused::Inside(reason) | Refused::Unrunnable(reason) => reason,
        }
    }
}

/// The file a process without trust starts for `program`, a path with a directory (`bin/tool`, `/opt/tool/bin/tool`):
/// the absolute path it names from `from`, the directory the process runs in, its `.` and `..` steps taken from its text
/// ([`lexical`]), when that is [`admissible`] outside `excluded` (the examined repository, the directory the process runs
/// in, and the checkouts each is in), as named and with its links resolved, on Windows without regard to case. One inside
/// them names a program the repository chose, so it never starts without trust, however it is reached (a relative path,
/// `..`, an absolute path or a link); nor does one that isn't a file this process may start as it is named, or, on
/// Windows, one with a drive but no root ([`drive_relative`]), which names a file from this process's directory on that
/// drive, not from `from`. Starting the file returned starts what was checked.
pub fn named_path(program: &str, from: &Path, excluded: &[&Path]) -> Result<PathBuf, Refused> {
    if drive_relative(program, cfg!(windows)) {
        return Err(Refused::Unrunnable(format!(
            "{program} names a drive without its root, which is read from this process's directory on that drive rather than the one the program runs in: name it by its full path"
        )));
    }
    let joined = from.join(program);
    let file = lexical(&std::path::absolute(&joined).unwrap_or(joined));
    if admissible(&file, excluded) {
        Ok(file)
    } else if admissible(&file, &[]) {
        Err(Refused::Inside(format!(
            "{program} is inside the examined repository or the directory it runs in, where a program never runs from without --trust"
        )))
    } else {
        Err(Refused::Unrunnable(format!(
            "{program} isn't a program that can run here: name a program this process may start, outside the repository"
        )))
    }
}

/// Whether `program` names, on `windows`, a path from a drive's current directory: a drive with no root after it
/// (`C:tool`, `C:dir\tool`), which Windows reads from the current directory this process keeps for that drive. A drive
/// with its root (`C:\tool`), a UNC or verbatim path, and any path elsewhere, isn't.
pub fn drive_relative(program: &str, windows: bool) -> bool {
    let bytes = program.as_bytes();
    windows && bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && !matches!(bytes.get(2), Some(b'\\' | b'/'))
}

/// `path` with its `.` steps dropped and each `..` step taking away the name before it, from its text alone, never
/// above its root: the path a relative program named from where it runs (`../tools/tool`) is checked and started as, so
/// the directory it is named from is a step on the way, not a place it is in. Windows names a path the same way.
fn lexical(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut kept = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if matches!(kept.components().next_back(), Some(Component::Normal(_))) {
                    kept.pop();
                }
            }
            other => kept.push(other),
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::drive_relative;

    #[test]
    fn a_drive_without_its_root_is_drive_relative_on_windows_alone() {
        for program in ["C:tool.exe", r"C:dir\tool.exe", "c:dir/tool", "C:"] {
            assert!(drive_relative(program, true), "{program}");
            assert!(!drive_relative(program, false), "{program}");
        }
        for program in [
            r"C:\dir\tool.exe",
            "C:/dir/tool",
            r"\\server\share\tool.exe",
            r"\\?\C:\tool.exe",
            r"dir\tool",
            "1:tool",
        ] {
            assert!(!drive_relative(program, true), "{program}");
        }
    }
}
