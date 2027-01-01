//! How a program is found on a search path: never in a relative directory, by its absolute path, and on Windows with a
//! pinned extension order ([`search`]). The runner finds the programs it starts with it, and an extractor finds the Git
//! it reads the revision with ([`crate::Context`]), so both keep the same rules. A bridge that starts a program written
//! in another language gives it a search path with the directories of the programs that program runs by name first,
//! each found by the same rules ([`confine`]).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

mod child_path;
mod links;
mod named;
mod repository;
mod roots;
mod worktrees;

pub use child_path::{
    ChildPath, GIT, GIT_NEEDED, GIT_VARIABLE, NO_CURRENT_DIRECTORY, NO_GIT, NO_SEARCH_PATH, UNSAFE_PATH, child_path, confine,
    or_no_search_path,
};
#[allow(deprecated)]
pub use links::links_into;
#[allow(deprecated)]
pub use named::{Refused, drive_relative, named_path};
#[allow(deprecated)]
pub use repository::{excluded_from, in_checkout, repository_directories, repository_directories_from};
#[allow(deprecated)]
pub use roots::Held;
use roots::{Roots, roots};
#[allow(deprecated)]
pub use worktrees::checkouts;

/// Whether `program` names a path with a directory in it, by this platform's separators (`.venv/bin/python`, or
/// `.venv\Scripts\python.exe` on Windows): one found from where it runs, not on `PATH`.
pub fn has_directory(program: &str) -> bool {
    program.chars().any(std::path::is_separator)
}

/// Whether `program` runs as written rather than being found on a search path: a path with a directory
/// ([`has_directory`]), or on `windows` one with a drive or a stream (`C:tool`, `tool.exe::$DATA`), which Windows reads
/// as a path. The runner, the SDK's tool runner and `projections doctor` all ask this, so they agree on which names
/// they look for.
pub fn runs_as_written(program: &str, windows: bool) -> bool {
    has_directory(program) || (windows && program.contains(':'))
}

/// The extensions a bare name is found with on Windows, in the order they're tried: `PATHEXT`'s usual order, pinned so
/// the inherited `PATHEXT` doesn't change which file runs. Batch files (`.bat`, `.cmd`), such as `elixir.bat` and
/// `npm.cmd`, run through Rust's own spawning, which escapes each argument for `cmd.exe`.
pub const WINDOWS_EXTENSIONS: [&str; 4] = ["com", "exe", "bat", "cmd"];

/// Whether `program` is a bare name: one file name, with neither a directory, a drive (`C:tool`, drive-relative on
/// Windows) nor an extension (`elixir`, `npm`), which a search path finds, on Windows with one of
/// [`WINDOWS_EXTENSIONS`]. As Rust's own lookup reads it, any dot gives a name its extension, so `.cmd` has one.
pub fn is_bare(program: &str) -> bool {
    !program.is_empty() && !has_directory(program) && !program.contains([':', '.'])
}

/// Whether `program` is a batch file as Rust's spawning reads its name: ending in `.bat` or `.cmd`, in any case, a file
/// named only that (`.cmd`) too, with the trailing dots and spaces Windows drops from a file name (`tool.cmd.`) dropped
/// first.
pub fn is_batch(program: &str) -> bool {
    let trimmed = program.trim_end_matches(['.', ' ']).to_ascii_lowercase();
    trimmed.ends_with(".bat") || trimmed.ends_with(".cmd")
}

/// The search path `environment` gives a child process: on `windows`, whose variable names ignore case, the last of
/// its spellings (`PATH`, `Path`) in the map's order, which is the one the child sees, since a later one replaces an
/// earlier; elsewhere `PATH` alone, as `Path` is another variable there.
pub fn path_of(environment: &std::collections::BTreeMap<String, String>, windows: bool) -> Option<std::ffi::OsString> {
    if !windows {
        return environment.get("PATH").map(std::ffi::OsString::from);
    }
    environment
        .iter()
        .rfind(|(name, _)| name.eq_ignore_ascii_case("PATH"))
        .map(|(_, path)| std::ffi::OsString::from(path))
}

/// The file `program` runs as from the search path `path`, if any: on `windows`, a bare name with each of
/// [`WINDOWS_EXTENSIONS`] in turn in each directory, and a name with an extension as it is; elsewhere, the name as it
/// is. On `windows`, a file Rust wouldn't start as found is passed over: one beside an `.exe` of its own name plus
/// `.exe` (`tool.cmd` beside `tool.cmd.exe`), which Rust tries first; elsewhere, so is a file without an execute bit,
/// which the system's lookup passes over too. With `excluded` (`Some(&[])` for a plain search of `PATH`), a relative
/// directory of `path` is passed over, and so is a file that is, or whose directory is, in one of `excluded` or a checkout of their repositories, as named or with its links resolved, or whose location can't be
/// resolved; and when one of `excluded` can't be resolved, nothing is found.
pub fn search(program: &str, path: &OsStr, windows: bool, excluded: Option<&[&Path]>) -> Option<PathBuf> {
    let names: Vec<String> = if windows && is_bare(program) {
        WINDOWS_EXTENSIONS
            .iter()
            .map(|extension| format!("{program}.{extension}"))
            .collect()
    } else {
        vec![program.to_owned()]
    };
    let roots = match excluded {
        Some(excluded) => Some(roots(excluded)?),
        None => None,
    };
    std::env::split_paths(path)
        .filter(|directory| roots.is_none() || directory.is_absolute())
        .flat_map(|directory| names.iter().map(move |name| directory.join(name)))
        .find(|candidate| {
            candidate.is_file()
                && (windows || executable(candidate))
                && !(windows && shadowed(candidate))
                && roots
                    .as_ref()
                    .is_none_or(|roots| candidate.is_absolute() && outside(candidate, roots))
        })
}

/// Whether this process may start `file`, on Unix, as the system's lookup asks (`access(X_OK)`), so a file only another
/// user may run is passed over; elsewhere, always.
fn executable(file: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let Ok(name) = std::ffi::CString::new(file.as_os_str().as_bytes()) else {
            return false;
        };
        // SAFETY: `name` is a NUL-terminated path that outlives the call, which only reads it.
        file.is_file() && unsafe { libc::access(name.as_ptr(), libc::X_OK) } == 0
    }
    #[cfg(not(unix))]
    {
        let _ = file;
        true
    }
}

/// Whether `file`, found earlier, is still one [`search`] would find outside `excluded`: an absolute path to a file Rust
/// would start as it is, whose location is outside `excluded`.
#[deprecated(
    note = "Every run is trusted, so nothing keeps programs out of the repository any more (deprecations: rust-sdk-program-exclusions)"
)]
pub fn admissible(file: &Path, excluded: &[&Path]) -> bool {
    file.is_absolute()
        && file.is_file()
        && executable(file)
        && !(cfg!(windows) && shadowed(file))
        && roots(excluded).is_some_and(|roots| outside(file, &roots))
}

/// The Git directory `top` stands for: its `.git` when Git takes that for a checkout's (a directory, or a file naming
/// one), else `top` itself when it is a Git directory (a bare repository, or a worktree's own under `worktrees`).
fn git_directory_of(top: &Path) -> Option<PathBuf> {
    let dot_git = top.join(".git");
    if git_directory(&dot_git) {
        if dot_git.is_dir() {
            Some(dot_git)
        } else {
            gitfile_target(&dot_git)
        }
    } else if is_git_directory(top) {
        Some(top.to_path_buf())
    } else {
        None
    }
}

/// Whether `file` and its directory, as named and with their links resolved, are all outside `roots` ([`Roots::hold`]); a
/// file or a directory whose links can't be resolved isn't.
fn outside(file: &Path, roots: &Roots) -> bool {
    let (Some(directory), Ok(resolved)) = (file.parent(), file.canonicalize()) else {
        return false;
    };
    let Ok(resolved_directory) = directory.canonicalize() else {
        return false;
    };
    [file, directory, &resolved, &resolved_directory]
        .iter()
        .all(|path| !roots.hold(path, cfg!(windows)))
}

/// Whether `path` is `root` or inside it, component by component: on `windows`, whose file names ignore case, without
/// regard to case, so `C:\REPO\bin` is inside `C:\repo`.
pub fn within(path: &Path, root: &Path, windows: bool) -> bool {
    if !windows {
        return path.starts_with(root);
    }
    let folded = |path: &Path| -> Vec<String> {
        path.components()
            .map(|component| component.as_os_str().to_string_lossy().to_lowercase())
            .collect()
    };
    let (path, root) = (folded(path), folded(root));
    path.len() >= root.len() && path[..root.len()] == root[..]
}

/// Whether `directory`, as named and with its links resolved, is outside every one of `excluded` and every checkout of
/// their repositories. Not when either can't be resolved.
#[deprecated(
    note = "Every run is trusted, so nothing keeps programs out of the repository any more (deprecations: rust-sdk-program-exclusions)"
)]
pub fn beyond(directory: &Path, excluded: &[&Path]) -> bool {
    let (Some(roots), Ok(resolved)) = (roots(excluded), directory.canonicalize()) else {
        return false;
    };
    [directory, resolved.as_path()].iter().all(|path| !roots.hold(path, cfg!(windows)))
}

/// Whether Rust would start another file than `file`, an absolute path: for one that doesn't end in `.exe`, Rust first
/// tries the path with `.exe` appended, and takes it if anything is there (a directory or a dangling link too), when it
/// then fails to start.
fn shadowed(file: &Path) -> bool {
    let name = file.to_string_lossy();
    !name.to_ascii_lowercase().ends_with(".exe") && std::fs::symlink_metadata(format!("{name}.exe")).is_ok()
}

/// The directories of the search path `path` that are absolute and outside every one of `excluded` and every checkout
/// of their repositories, as named and with their links resolved, on `windows` without regard to case; none when one of
/// `excluded` can't be resolved.
#[deprecated(
    note = "Every run is trusted, so nothing keeps programs out of the repository any more (deprecations: rust-sdk-program-exclusions)"
)]
pub fn kept_directories(path: &OsStr, excluded: &[&Path], windows: bool) -> Vec<PathBuf> {
    kept(path, excluded, windows)
}

/// The absolute directories of the search path `path` that exist, in its order: those a program is found in
/// ([`search`]), as a search path without relative directories lists them.
pub fn absolute_directories(path: &OsStr) -> Vec<PathBuf> {
    kept(path, &[], false)
}

/// [`kept_directories`].
fn kept(path: &OsStr, excluded: &[&Path], windows: bool) -> Vec<PathBuf> {
    let Some(roots) = roots(excluded) else {
        return Vec::new();
    };
    std::env::split_paths(path)
        .filter(|directory| {
            directory.is_absolute()
                && directory.canonicalize().is_ok_and(|resolved| {
                    [directory.as_path(), resolved.as_path()]
                        .iter()
                        .all(|path| !roots.hold(path, windows))
                })
        })
        .collect()
}

/// Where the checkout a directory is in begins, as Git finds it, before Git is asked.
/// The nearest directory at or above `path` whose `.git` Git would take for a checkout's, as Git finds the checkout.
/// When there is none, the highest one holding any `.git` at all, since excluding too much is safe and too little isn't;
/// `path` itself only when no directory above it holds a `.git`.
pub fn enclosing_checkout(path: &Path) -> PathBuf {
    let start = crate::canonical(path).unwrap_or_else(|_| path.to_path_buf());
    if let Some(valid) = start.ancestors().find(|directory| git_directory(&directory.join(".git"))) {
        return valid.to_path_buf();
    }
    start
        .ancestors()
        .filter(|directory| std::fs::symlink_metadata(directory.join(".git")).is_ok())
        .last()
        .map_or_else(|| path.to_path_buf(), Path::to_path_buf)
}

/// Whether Git takes `dot_git` for a checkout's: a directory Git takes for a Git directory ([`is_git_directory`]), or a
/// `.git` file (a worktree's, a submodule's) naming one, either reached through a link too, as Git follows one. Git
/// passes over a directory it doesn't take, an empty one too, and looks further up. It stops at a file that names none,
/// with an error, so nothing runs there; this looks further up past one too, which excludes only more.
fn git_directory(dot_git: &Path) -> bool {
    match std::fs::metadata(dot_git) {
        Ok(metadata) if metadata.is_dir() => is_git_directory(dot_git),
        Ok(metadata) if metadata.is_file() => gitfile_target(dot_git).is_some_and(|target| is_git_directory(&target)),
        _ => false,
    }
}

/// Whether `directory` is one Git takes for a Git directory, as its own `is_git_directory` asks: it holds a valid
/// `HEAD` and, in it or in the directory its `commondir` names, `objects` and `refs`.
fn is_git_directory(directory: &Path) -> bool {
    let common = common_directory(directory);
    directory.is_dir()
        && !irregular(&directory.join("commondir"))
        && valid_head(&directory.join("HEAD"))
        && common.join("objects").is_dir()
        && common.join("refs").is_dir()
}

/// The bytes of `path` when, its links followed, it is a regular file; `None` for anything else, such as a FIFO or a
/// device a Git directory's file links to, which could block a read or never end it. Checked on the handle opened, which
/// on Unix opens without waiting for a FIFO's writer, so nothing swapped in between a check and the read is read.
fn regular_file(path: &Path) -> Option<Vec<u8>> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NONBLOCK);
    }
    // Elsewhere, opening a pipe may wait for it, so it is passed over before it is opened.
    if !cfg!(unix) && !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut file = options.open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut file, &mut bytes).ok()?;
    Some(bytes)
}

/// Whether something is at `path`, its links followed, that isn't a regular file: a Git directory whose `commondir` is
/// one isn't taken for one.
fn irregular(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|metadata| !metadata.is_file())
}

/// The Git directory the `.git` file `gitfile` names, as Git's `read_gitfile` reads it: after `gitdir: `, without the
/// line breaks that end it, relative to the file's directory unless absolute. `None` without that prefix or a path.
fn gitfile_target(gitfile: &Path) -> Option<PathBuf> {
    let bytes = regular_file(gitfile)?;
    let named = bytes.strip_prefix(b"gitdir: ")?;
    let end = named
        .iter()
        .rposition(|byte| !matches!(byte, b'\n' | b'\r'))
        .map_or(0, |last| last + 1);
    let named = &named[..end];
    if named.is_empty() {
        return None;
    }
    Some(gitfile.parent()?.join(path_from_bytes(named)))
}

/// The directory holding `dot_git`'s objects and refs: the one its `commondir` names, relative to it unless absolute, or
/// `dot_git` itself. Its bytes are the path, whatever they are: on Windows read as UTF-8, as Git reads them there.
fn common_directory(dot_git: &Path) -> PathBuf {
    match regular_file(&dot_git.join("commondir")) {
        Some(bytes) => dot_git.join(path_from_bytes(trim_end(&bytes))),
        None => dot_git.to_path_buf(),
    }
}

/// The path `bytes` name: as they are on Unix, and as UTF-8 elsewhere, lossy only where they aren't UTF-8.
fn path_from_bytes(bytes: &[u8]) -> PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        PathBuf::from(std::ffi::OsStr::from_bytes(bytes))
    }
    #[cfg(not(unix))]
    {
        PathBuf::from(String::from_utf8_lossy(bytes).into_owned())
    }
}

/// `bytes` without the ASCII whitespace that ends them.
fn trim_end(bytes: &[u8]) -> &[u8] {
    let end = bytes
        .iter()
        .rposition(|byte| !byte.is_ascii_whitespace())
        .map_or(0, |last| last + 1);
    &bytes[..end]
}

/// Whether `head` is a `HEAD` Git takes, as its `validate_headref` asks: a link into `refs/`, `ref: refs/…`, or an object
/// ID (40 or 64 hexadecimal digits).
fn valid_head(head: &Path) -> bool {
    if let Ok(target) = std::fs::read_link(head) {
        // Its bytes, as Git compares them: a whole `refs` or `refs\…` isn't one.
        return target.as_os_str().as_encoded_bytes().starts_with(b"refs/");
    }
    // Read as bytes: a branch's name may be any, `caf\xe9` too, which Git takes.
    let Some(bytes) = regular_file(head) else {
        return false;
    };
    let bytes = trim_end(&bytes);
    match bytes.strip_prefix(b"ref:") {
        Some(reference) => reference.trim_ascii_start().starts_with(b"refs/"),
        None => matches!(bytes.len(), 40 | 64) && bytes.iter().all(u8::is_ascii_hexdigit),
    }
}

#[cfg(test)]
#[path = "programs_tests.rs"]
pub(crate) mod tests;
