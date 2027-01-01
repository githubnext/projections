//! The checkouts of a Git directory, as Git records them: the repository's code is in every one of them, so
//! [`super::search`] keeps out each checkout of an excluded one's repository.

use std::path::{Path, PathBuf};

/// The checkouts of the Git directory `git`, any of its repository's (a worktree's own, `.git/worktrees/<name>`, too):
/// the one holding the `.git` it, or its common directory (`commondir`), is in or under (a submodule's is in its
/// superproject's `.git/modules`), each one the common directory's `core.worktree` names (a submodule's own), in its
/// `config` or its `config.worktree` (which Git reads under `extensions.worktreeConfig`; read either way, since
/// excluding more is safe), and the common directory's linked worktrees (each `worktrees/<name>/gitdir` names the
/// `.git` file at the top of one, and its own `config.worktree` may name another). When `git`'s common directory is
/// elsewhere, `git`'s own configs and `worktrees` are read too. The files a config includes aren't read: a checkout
/// only they name is found from its own `.git`, if it has one ([`super::kept_directories`]).
#[deprecated(
    note = "Every run is trusted, so nothing keeps programs out of the repository any more (deprecations: rust-sdk-program-exclusions)"
)]
pub fn checkouts(git: &Path) -> Vec<PathBuf> {
    let common = super::common_directory(git);
    let mut found: Vec<PathBuf> = holding(git).into_iter().collect();
    found.extend(holding(&common).filter(|holder| !found.contains(holder)));
    let directories: &[&Path] = if common == git { &[&common] } else { &[&common, git] };
    for directory in directories {
        found.extend(configured(directory));
        if let Ok(entries) = std::fs::read_dir(directory.join("worktrees")) {
            for entry in entries.flatten() {
                let own = entry.path();
                found.extend(configured(&own));
                if let Some(named) = super::regular_file(&own.join("gitdir"))
                    && let Some(checkout) = own.join(super::path_from_bytes(named.trim_ascii_end())).parent()
                {
                    found.push(checkout.to_path_buf());
                }
            }
        }
    }
    found
}

/// Each checkout the Git directory `directory`'s `config` and `config.worktree` name as `core.worktree`, relative to
/// it unless absolute.
fn configured(directory: &Path) -> Vec<PathBuf> {
    ["config", "config.worktree"]
        .iter()
        .filter_map(|name| super::regular_file(&directory.join(name)))
        .flat_map(|config| core_worktrees(&config))
        .map(|worktree| directory.join(worktree))
        .collect()
}

/// The checkout holding the `.git` that `git` is, or is under.
fn holding(git: &Path) -> Option<PathBuf> {
    git.ancestors()
        .find(|directory| directory.file_name().is_some_and(|name| name == ".git"))
        .and_then(Path::parent)
        .map(Path::to_path_buf)
}

/// Every `worktree` of a Git config's `[core]` sections, as Git writes one for a submodule: Git takes the last, but each
/// may name a checkout of the repository, so all are kept. Read as Git reads a config, apart from its includes: an entry
/// may follow its section's header on the same line (`[core] worktree = ../child`), and a value may continue onto the
/// next line after a trailing backslash.
fn core_worktrees(config: &[u8]) -> Vec<PathBuf> {
    let mut rest = config.strip_prefix(b"\xef\xbb\xbf").unwrap_or(config);
    let (mut core, mut worktrees) = (false, Vec::new());
    loop {
        rest = rest.trim_ascii_start();
        let Some(&first) = rest.first() else {
            break;
        };
        if first == b'[' {
            // The section's name runs to its `]`; an entry or a comment may follow on the same line.
            let end = rest.iter().position(|byte| matches!(byte, b']' | b'\n')).unwrap_or(rest.len());
            core = rest[1..end].trim_ascii().eq_ignore_ascii_case(b"core");
            rest = rest.get(end + 1..).unwrap_or_default();
            continue;
        }
        let name_end = rest
            .iter()
            .position(|byte| !(byte.is_ascii_alphanumeric() || *byte == b'-'))
            .unwrap_or(rest.len());
        let after = without_spaces(&rest[name_end..]);
        match after.strip_prefix(b"=") {
            Some(raw) if name_end > 0 => {
                let (value, next) = config_value(raw);
                if core && rest[..name_end].eq_ignore_ascii_case(b"worktree") {
                    worktrees.push(super::path_from_bytes(&value));
                }
                rest = next;
            }
            // A comment, an entry without a value, or a line Git wouldn't read: passed over to its end.
            _ => rest = after_line(rest),
        }
    }
    worktrees
}

/// What follows the line `bytes` begins on.
fn after_line(bytes: &[u8]) -> &[u8] {
    bytes
        .iter()
        .position(|byte| *byte == b'\n')
        .map_or(&[][..], |end| &bytes[end + 1..])
}

/// `bytes` without the spaces and tabs that begin it, which, unlike a line break, don't end an entry.
fn without_spaces(bytes: &[u8]) -> &[u8] {
    let start = bytes.iter().position(|byte| !matches!(byte, b' ' | b'\t')).unwrap_or(bytes.len());
    &bytes[start..]
}

/// Whether Git trims `byte` from a value's ends: a space, a tab or a carriage return, never a form feed or a vertical
/// tab. Between other bytes, it is kept as it is.
fn git_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r')
}

/// A Git config value at the start of `raw`, as Git reads it, and what follows its line: double quotes removed, `\\`,
/// `\"`, `\n`, `\t` and `\b` unescaped, a backslash before a line break continuing it onto the next line, ended by a
/// line break or by `#` or `;` outside quotes (a comment, to the end of the line), and trimmed of the spaces outside
/// quotes at its ends ([`git_space`]), those between other bytes kept as they are. A carriage return before a line
/// break is dropped with it.
fn config_value(raw: &[u8]) -> (Vec<u8>, &[u8]) {
    let (mut value, mut kept, mut quoted, mut escaped) = (Vec::new(), 0, false, false);
    let mut index = 0;
    while let Some(&byte) = raw.get(index) {
        index += 1;
        let line_break = byte == b'\n' || (byte == b'\r' && raw.get(index) == Some(&b'\n'));
        if line_break && byte == b'\r' {
            index += 1;
        }
        if escaped {
            escaped = false;
            if line_break {
                continue;
            }
            value.push(match byte {
                b'n' => b'\n',
                b't' => b'\t',
                b'b' => 0x08,
                other => other,
            });
            kept = value.len();
        } else if line_break {
            break;
        } else if byte == b'\\' {
            escaped = true;
        } else if byte == b'"' {
            quoted = !quoted;
            kept = value.len();
        } else if !quoted && (byte == b'#' || byte == b';') {
            index = raw.len() - after_line(&raw[index..]).len();
            break;
        } else if !quoted && git_space(byte) && value.is_empty() {
            continue;
        } else {
            value.push(byte);
            if quoted || !git_space(byte) {
                kept = value.len();
            }
        }
    }
    value.truncate(kept);
    (value, &raw[index..])
}

#[cfg(test)]
#[path = "worktrees_tests.rs"]
mod tests;
