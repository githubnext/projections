//! How a process without trust starts a program named by a path rather than found on a search path: only outside the
//! examined repository, by the absolute path checked ([`named_path`]).

use super::admissible;
use std::path::{Path, PathBuf};

/// Why a process without trust doesn't start a program named by a path ([`named_path`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// It is inside one of the excluded directories: a program the examined repository chose.
    Inside(String),
    /// It isn't a file this process may start as it is named.
    Unrunnable(String),
}

impl Refused {
    /// Why, in a sentence that names the program as it was given and ends without a full stop.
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
/// `..`, an absolute path or a link); nor does one that isn't a file this process may start as it is named. Starting the
/// file returned starts what was checked.
pub fn named_path(program: &str, from: &Path, excluded: &[&Path]) -> Result<PathBuf, Refused> {
    let joined = from.join(program);
    let file = lexical(&std::path::absolute(&joined).unwrap_or(joined));
    if admissible(&file, excluded) {
        Ok(file)
    } else if admissible(&file, &[]) {
        Err(Refused::Inside(format!(
            "{program} is inside the examined repository or the directory it runs in, where a program never runs from without --trust"
        )))
    } else {
        Err(Refused::Unrunnable(format!("{program} isn't a program that can run here")))
    }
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
