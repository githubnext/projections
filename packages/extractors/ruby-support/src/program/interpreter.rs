//! Which Ruby runs a built-in's program: the machine's, never one the examined repository controls, such as a script
//! named `ruby` it puts on `PATH`, or a Ruby its version manager's files in the repository point at. The launcher is
//! resolved to the file it runs, through `PATH` and symlinks, before it runs, and one inside the repository is passed
//! over ([`resolve`]). The same rule as python-support's, kept beside it so each interim bridge is deleted on its own.

use anyhow::{Result, bail};
use projections_extractor_sdk::Context;
use std::path::{Path, PathBuf};

/// The launcher, as Ruby is called on every platform: `ruby` (`ruby.exe` on Windows).
pub const LAUNCHER: &str = "ruby";

/// The first file named `program` on `path` outside `repositories` (canonical directories). One inside, or linking into
/// one, is passed over, so a Ruby the repository holds never runs.
pub fn resolve(program: &str, path: Option<&str>, repositories: &[PathBuf]) -> Result<PathBuf> {
    resolve_from(program, path, repositories, &std::env::current_dir()?)
}

/// [`resolve`], with `path`'s relative directories found from `base`: the file is checked and returned as an absolute
/// path, so it is the one that runs from any directory, such as the project's.
fn resolve_from(program: &str, path: Option<&str>, repositories: &[PathBuf], base: &Path) -> Result<PathBuf> {
    let found = on_path(program, path, base);
    match found.iter().find(|file| !inside(file, repositories)) {
        Some(file) => Ok(file.clone()),
        None if found.is_empty() => bail!("{program} isn't on PATH"),
        None => bail!(
            "{program} is on PATH only inside the repository ({}), which controls what it runs",
            found[0].display()
        ),
    }
}

/// Whether `file`, as it is named, as its directory resolves through links (a checkout reached through a link to it,
/// whose virtual environment links its interpreter out of it) or as it resolves itself, is inside one of `repositories`.
fn inside(file: &Path, repositories: &[PathBuf]) -> bool {
    let canonical = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
    let directory = file
        .parent()
        .and_then(|parent| parent.canonicalize().ok())
        .zip(file.file_name())
        .map(|(parent, name)| parent.join(name));
    [Some(file.to_path_buf()), directory, Some(canonical)]
        .iter()
        .flatten()
        .any(|file| repositories.iter().any(|repository| file.starts_with(repository)))
}

/// Every file named `program` (or, on Windows, `program.exe`) in the directories of `path`, in order, a relative
/// directory found from `base`.
fn on_path(program: &str, path: Option<&str>, base: &Path) -> Vec<PathBuf> {
    let mut names = vec![program.to_owned()];
    let executable = format!("{program}{}", std::env::consts::EXE_SUFFIX);
    if executable != program {
        names.push(executable);
    }
    let Some(path) = path else {
        return Vec::new();
    };
    std::env::split_paths(path)
        .map(|directory| base.join(directory))
        .flat_map(|directory| names.iter().map(move |name| directory.join(name)))
        .filter(|candidate| candidate.is_file() && runnable(candidate))
        .collect()
}

/// Whether `file` may run: on Unix, one of its execute bits is set, so a non-executable file of the name earlier on
/// `PATH` doesn't hide one that runs; elsewhere, any file.
fn runnable(file: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.metadata().is_ok_and(|metadata| metadata.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        let _ = file;
        true
    }
}

/// The directories holding the examined repository, canonical: its root and the working checkout, where there are any
/// on disk, and, for a commit read from Git objects, its Git directory and every checkout of it. No interpreter inside
/// them runs ([`resolve`]).
pub fn repositories(cx: &Context) -> Vec<PathBuf> {
    let repository = &cx.request()["repository"];
    let mut directories: Vec<PathBuf> = ["root", "checkout"]
        .iter()
        .filter_map(|key| repository[*key].as_str().map(PathBuf::from))
        .collect();
    // A commit read from Git objects has no root or checkout: its Git directory and its checkouts, one of which the
    // run may have started in, are the repository's.
    if let Some(git) = repository["git"]["directory"].as_str().map(Path::new) {
        directories.push(git.to_path_buf());
        directories.extend(checkouts(git));
    }
    directories.iter().filter_map(|directory| directory.canonicalize().ok()).collect()
}

/// The checkouts of the Git directory `git`: the one holding the `.git` it is in or under (a submodule's is in its
/// superproject's `.git/modules`), the one its `core.worktree` names (a submodule's own), and its linked worktrees
/// (each `worktrees/<name>/gitdir` names the `.git` file at the top of one).
fn checkouts(git: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = git
        .ancestors()
        .find(|directory| directory.file_name().is_some_and(|name| name == ".git"))
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .into_iter()
        .collect();
    if let Some(worktree) = std::fs::read(git.join("config")).ok().as_deref().and_then(core_worktree) {
        found.push(git.join(worktree));
    }
    if let Ok(entries) = std::fs::read_dir(git.join("worktrees")) {
        found.extend(entries.flatten().filter_map(|entry| {
            let named = std::fs::read(entry.path().join("gitdir")).ok()?;
            entry.path().join(os_path(named.trim_ascii_end())).parent().map(Path::to_path_buf)
        }));
    }
    found
}

/// The `worktree` of the `[core]` section of a Git config's bytes, as Git writes it for a submodule.
fn core_worktree(config: &[u8]) -> Option<PathBuf> {
    let mut core = false;
    for line in config.split(|byte| *byte == b'\n').map(<[u8]>::trim_ascii) {
        if let Some(header) = line.strip_prefix(b"[") {
            // The section's name runs to its `]`; a comment may follow.
            let name = header.split(|byte| *byte == b']').next().unwrap_or_default();
            core = name.trim_ascii().eq_ignore_ascii_case(b"core");
        } else if core
            && let Some((key, value)) = line.split(|byte| *byte == b'=').collect::<Vec<_>>().split_first()
            && key.trim_ascii().eq_ignore_ascii_case(b"worktree")
        {
            return Some(os_path(&config_value(&value.join(&b'='))));
        }
    }
    None
}

/// A Git config value as Git reads it: double quotes removed, `\\`, `\"`, `\n`, `\t` and `\b` unescaped, ended by
/// `#` or `;` outside quotes, and trimmed of the whitespace outside quotes at its ends.
fn config_value(raw: &[u8]) -> Vec<u8> {
    let (mut value, mut kept, mut quoted, mut escaped) = (Vec::new(), 0, false, false);
    for &byte in raw {
        if escaped {
            value.push(match byte {
                b'n' => b'\n',
                b't' => b'\t',
                b'b' => 0x08,
                other => other,
            });
            escaped = false;
            kept = value.len();
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == b'"' {
            quoted = !quoted;
            kept = value.len();
        } else if !quoted && (byte == b'#' || byte == b';') {
            break;
        } else if !quoted && byte.is_ascii_whitespace() && value.is_empty() {
            continue;
        } else {
            value.push(byte);
            if quoted || !byte.is_ascii_whitespace() {
                kept = value.len();
            }
        }
    }
    value.truncate(kept);
    value
}

/// A path from the bytes Git wrote for it: as they are on Unix, where a path may be any bytes, else as UTF-8.
fn os_path(bytes: &[u8]) -> PathBuf {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A script at `file` that may run.
    fn script(file: &Path) {
        fs::write(file, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    #[test]
    fn a_ruby_inside_the_repository_is_passed_over() {
        let scratch = crate::program::tests::scratch("interpreter");
        let repository = scratch.join("repository");
        let tools = scratch.join("tools");
        fs::create_dir_all(repository.join("bin")).unwrap();
        fs::create_dir_all(&tools).unwrap();
        script(&repository.join("bin/ruby"));
        script(&tools.join("ruby"));
        let repositories = [repository.canonicalize().unwrap()];
        let path = std::env::join_paths([repository.join("bin"), tools.clone()]).unwrap();
        assert_eq!(resolve("ruby", path.to_str(), &repositories).unwrap(), tools.join("ruby"));
        let only = std::env::join_paths([repository.join("bin")]).unwrap();
        assert!(resolve("ruby", only.to_str(), &repositories).is_err());
    }
}
