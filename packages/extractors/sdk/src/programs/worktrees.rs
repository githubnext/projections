//! The checkouts of a Git directory, as Git records them: the repository's code is in every one of them, so a program
//! found without trust is never one in any ([`super::search`] keeps out each checkout of an excluded one's repository).

use std::path::{Path, PathBuf};

/// The checkouts of the Git directory `git`: the one holding the `.git` it is in or under (a submodule's is in its
/// superproject's `.git/modules`), the one its `core.worktree` names (a submodule's own), and its linked worktrees
/// (each `worktrees/<name>/gitdir` names the `.git` file at the top of one).
pub fn checkouts(git: &Path) -> Vec<PathBuf> {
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
            entry
                .path()
                .join(super::path_from_bytes(named.trim_ascii_end()))
                .parent()
                .map(Path::to_path_buf)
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
            return Some(super::path_from_bytes(&config_value(&value.join(&b'='))));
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

#[cfg(test)]
#[path = "worktrees_tests.rs"]
mod tests;
