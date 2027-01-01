//! Where a program named by a path rather than found on a search path is, when it is outside the directories given,
//! by the absolute path checked ([`named_path`]).

#[allow(deprecated)]
use super::admissible;
use std::path::{Path, PathBuf};

/// Why [`named_path`] gives no file for a program named by a path.
#[deprecated(
    note = "Every run is trusted, so nothing keeps programs out of the repository any more (deprecations: rust-sdk-program-exclusions)"
)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// It is inside one of the excluded directories: a program the examined repository chose.
    Inside(String),
    /// It isn't a file this process may start as it is named, or names one from a place other than where it runs (a
    /// drive without its root on Windows); the reason says what to name instead.
    Unrunnable(String),
}

#[allow(deprecated)]
impl Refused {
    /// Why, in a sentence that names the program as it was given and ends without a full stop: an
    /// [`Refused::Unrunnable`] one with what to name instead.
    pub fn reason(&self) -> &str {
        match self {
            Refused::Inside(reason) | Refused::Unrunnable(reason) => reason,
        }
    }
}

/// The file a process starts for `program`, a path with a directory (`bin/tool`, `/opt/tool/bin/tool`):
/// the path it names from `from`, the directory the process runs in (itself resolved as the system resolves it), with its
/// directory resolved as the system resolves it (links first, then `..`, so `link/../tool` is the file beside where `link` leads) and its own name kept (a
/// virtual environment's `python`, a link, keeps its name). It starts only when that file is [`admissible`] outside
/// `excluded` (the examined repository, the directory the process runs in, and the checkouts each is in), as named and
/// with its links resolved, on Windows without regard to case, and when the path as written, its `.` and `..` steps
/// taken from its text ([`lexical`]), isn't inside them either, however it is reached (a relative path, `..`, an absolute
/// path or a link). Nor does one
/// that isn't a file this process may start, one whose last step isn't a name (`.`, `..`), one whose directory or `from`
/// can't be resolved, or, on Windows, one with a drive but no root ([`drive_relative`]), which names a file from this process's
/// directory on that drive, not from `from`. Starting the file returned starts what was checked.
#[deprecated(
    note = "Every run is trusted, so nothing keeps programs out of the repository any more (deprecations: rust-sdk-program-exclusions)"
)]
#[allow(deprecated)]
pub fn named_path(program: &str, from: &Path, excluded: &[&Path]) -> Result<PathBuf, Refused> {
    if drive_relative(program, cfg!(windows)) {
        return Err(Refused::Unrunnable(format!(
            "{program} names a drive without its root, which is read from this process's directory on that drive rather than the one the program runs in: name it by its full path"
        )));
    }
    let unrunnable = || {
        Refused::Unrunnable(format!(
            "{program} isn't a program that can run here: name a program this process may start, outside the repository"
        ))
    };
    // The directory it runs in, as the system resolves it, so a spelling of it through a link and `..` (`alias/..`) is
    // the place it is, which the path as written is then checked against.
    let from = crate::canonical(from).map_err(|_| unrunnable())?;
    let named = from.join(program);
    let file = resolved_directory(program, &named).ok_or_else(unrunnable)?;
    if !admissible(&file, &[]) {
        return Err(unrunnable());
    }
    if admissible(&file, excluded) && !lexically_inside(&lexical(&named), excluded) {
        Ok(file)
    } else {
        Err(Refused::Inside(format!(
            "{program} is inside the examined repository or the directory it runs in"
        )))
    }
}

/// The file `named` (the absolute path `program` names) opens as: its directory resolved as the system resolves it,
/// links and `..` alike ([`crate::canonical`]), and its last name, as `program` ends, kept. `None` when `program` ends in
/// no name (a separator, `.` or `..`) or its directory can't be resolved.
fn resolved_directory(program: &str, named: &Path) -> Option<PathBuf> {
    let last = program.rsplit(std::path::is_separator).next().unwrap_or_default();
    if matches!(last, "" | "." | "..") {
        return None;
    }
    let directory = crate::canonical(named.parent()?).ok()?;
    Some(directory.join(named.file_name()?))
}

/// Whether `path`, as named, is held by `excluded` ([`super::Roots::hold`]: in one of them or their repositories' other
/// places, or in a checkout whose `.git` leads into one of those repositories, or under a `.git` that can't be placed),
/// on Windows without regard to case; and when one of `excluded` can't be resolved, as nothing is outside then.
fn lexically_inside(path: &Path, excluded: &[&Path]) -> bool {
    super::roots(excluded).is_none_or(|roots| roots.hold(path, cfg!(windows)))
}

/// Whether `program` names, on `windows`, a path from a drive's current directory: a drive with no root after it
/// (`C:tool`, `C:dir\tool`), which Windows reads from the current directory this process keeps for that drive. A drive
/// with its root (`C:\tool`), a UNC or verbatim path, and any path elsewhere, isn't.
#[deprecated(
    note = "Every run is trusted, so nothing keeps programs out of the repository any more (deprecations: rust-sdk-program-exclusions)"
)]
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
#[allow(deprecated)]
mod tests {
    use super::{Refused, drive_relative, named_path};
    use std::path::Path;

    #[cfg(unix)]
    #[test]
    fn the_directory_a_program_is_named_from_is_where_the_system_resolves_it() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let scratch = tempfile::tempdir().unwrap();
        let base = crate::canonical(scratch.path()).unwrap();
        let (repository, machine) = (base.join("repository"), base.join("machine"));
        std::fs::create_dir_all(repository.join("sub")).unwrap();
        std::fs::create_dir_all(&machine).unwrap();
        let tool = machine.join("tool");
        std::fs::write(&tool, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o755)).unwrap();
        // The repository's `bin` leads to the machine's tools, and `alias` into the repository: `alias/..` is the
        // repository, so its `bin/tool` is the repository's choice of program, however that directory is spelled.
        symlink(&machine, repository.join("bin")).unwrap();
        symlink(repository.join("sub"), base.join("alias")).unwrap();
        let spelled = base.join("alias").join("..");
        for from in [repository.as_path(), spelled.as_path()] {
            let refused = named_path("bin/tool", from, &[&repository, from]);
            assert!(matches!(refused, Err(Refused::Inside(_))), "{}: {refused:?}", from.display());
        }
        // From a directory outside the repository, the same file named through a link of its own runs.
        symlink(&machine, base.join("tools")).unwrap();
        let elsewhere = base.join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        assert_eq!(named_path("../tools/tool", &elsewhere, &[&repository, &elsewhere]).unwrap(), tool);
        // A directory that doesn't exist can't be run from.
        assert!(named_path("../tools/tool", Path::new("/no/such/directory"), &[&repository]).is_err());
    }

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
