//! What `init` checks, writing nothing, before it writes anything: that
//! `install` can write the skill where it goes, and Claude Code's copy where it
//! keeps one, so an invocation init rejects leaves the working tree as it was.
//! Each check follows the decisions `install` and `claude::mirror` make.

use anyhow::{Context, Result, bail, ensure};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

use super::{CLAUDE, Claude, FILE, Options, Plan, duplicates, only_the_skill_file, plan, real_directory, skills_directory};
use crate::skill::{NAME, written_by};

/// The symlinks `resolved` follows before it gives up: as many as Linux does.
const MAX_SYMLINKS: usize = 40;

/// Checks that `install` can write the skill: `--skills-dir` is a directory
/// inside the repository, and the skill, and Claude Code's copy where install
/// keeps one, can be made or updated. Returns the skill file's path, relative
/// to the root.
pub fn check(root: &Path, options: &Options) -> Result<String> {
    let contents = crate::skill::skill();
    let directory = skills_directory(root, options, &mut Vec::new())?;
    let skill = format!("{directory}/{NAME}");
    check_owned(root, &skill, &contents)?;
    if !claude_reads(root, &directory)? {
        let mirror_path = format!("{CLAUDE}/{NAME}");
        ensure!(
            !skill.starts_with(&format!("{mirror_path}/")),
            "--skills-dir must not be inside {mirror_path}, where init keeps Claude Code's copy of the skill"
        );
        mirror(root, &skill, options.claude, &contents)?;
    }
    Ok(format!("{skill}/{FILE}"))
}

/// Checks that `write_owned` can write `<skill>/SKILL.md`.
fn check_owned(root: &Path, skill: &str, contents: &str) -> Result<()> {
    match plan(root, skill, contents)? {
        Plan::Create => creatable(root, skill),
        Plan::Update => {
            ensure!(real_directory(root, skill), "{skill} must be a directory, not a symlink");
            Ok(())
        }
        Plan::Leave(_) => Ok(()),
    }
}

/// Whether `scaffold::create` can make `relative`: every part of it that exists
/// is a directory, not a symlink or a file.
fn creatable(root: &Path, relative: &str) -> Result<()> {
    let mut path = root.to_path_buf();
    for part in relative.split('/') {
        path.push(part);
        let Ok(metadata) = fs::symlink_metadata(&path) else {
            return Ok(());
        };
        ensure!(
            metadata.is_dir() && !metadata.is_symlink(),
            "{} must be a directory, not a symlink",
            path.display()
        );
    }
    Ok(())
}

/// Whether Claude Code will read `directory` once the skill is in it: it is
/// `.claude/skills`, or both lead to the same place. A `.claude/skills` that
/// will lead nowhere (a link through a directory that won't exist) isn't read,
/// so its copy is checked as install will make it. Where the skills directory's
/// place can't be told, it counts as yes, so nothing that would work is
/// rejected; a symlink loop is an error, since install can't read through it
/// either.
fn claude_reads(root: &Path, directory: &str) -> Result<bool> {
    if directory == CLAUDE {
        return Ok(true);
    }
    let Some(directory) = resolved(&root.join(directory), MAX_SYMLINKS, None)? else {
        return Ok(true);
    };
    // Install makes the skill's own directory, so a `..` that steps out of it resolves.
    let skill = directory.join(NAME);
    Ok(resolved(&root.join(CLAUDE), MAX_SYMLINKS, Some(&skill))?.is_some_and(|claude| claude == directory))
}

/// Where `path` will lead once the directories missing from it are made: its
/// canonical form, following symlinks, even ones that lead nowhere yet. A `..`
/// step resolves only out of a directory that exists, or that install makes
/// (an ancestor of `created`, or `created` itself). `None` where it won't lead
/// anywhere; an error for a symlink loop.
fn resolved(path: &Path, symlinks: usize, created: Option<&Path>) -> Result<Option<PathBuf>> {
    match path.canonicalize() {
        Ok(path) => return Ok(Some(path)),
        // Only a path that isn't there yet is resolved here; one that can't be (too many links on the way, say) is an
        // error, as install would meet it.
        Err(error) if !matches!(error.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory) => {
            bail!(
                "{} can't be resolved (a symlink loop, or too many links on the way): {error}",
                path.display()
            );
        }
        Err(_) => {}
    }
    if let Ok(target) = fs::read_link(path) {
        let Some(parent) = path.parent() else {
            return Ok(None);
        };
        let Some(symlinks) = symlinks.checked_sub(1) else {
            bail!("{} is a symlink loop", path.display());
        };
        return resolved(&parent.join(target), symlinks, created);
    }
    let Some(parent) = path.parent() else {
        return Ok(None);
    };
    if let Some(name) = path.file_name() {
        let Some(resolved_parent) = resolved(parent, symlinks, created)? else {
            return Ok(None);
        };
        let joined = resolved_parent.join(name);
        // Through a parent that resolved elsewhere, `name` may be a link there.
        if resolved_parent != parent && fs::symlink_metadata(&joined).is_ok() {
            return resolved(&joined, symlinks, created);
        }
        Ok(Some(joined))
    } else if path.ends_with("..") {
        let Some(parent) = resolved(parent, symlinks, created)? else {
            return Ok(None);
        };
        let made = parent.is_dir() || created.is_some_and(|created| created.starts_with(&parent));
        Ok(made.then(|| parent.parent().map(Path::to_path_buf)).flatten())
    } else {
        Ok(None)
    }
}

/// Checks that `claude::mirror` can do what it decides to.
fn mirror(root: &Path, skill: &str, claude: Option<Claude>, contents: &str) -> Result<()> {
    let mirror = format!("{CLAUDE}/{NAME}");
    let path = root.join(&mirror);
    let metadata = match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error).with_context(|| format!("Cannot read {mirror}")),
        // Install removes that copy as a duplicate before it looks.
        Ok(_) if removed(root, skill, &path) => None,
        Ok(metadata) => Some(metadata),
    };
    let Some(metadata) = metadata else {
        // `ensure_directory`, then a new link or copy.
        return match claude {
            Some(_) => creatable(root, CLAUDE),
            None => Ok(()),
        };
    };
    ensure!(real_directory(root, CLAUDE), "{CLAUDE} must be a directory, not a symlink");
    // A link or a file is kept, or replaced by a new copy.
    if metadata.is_symlink() || metadata.is_file() {
        return Ok(());
    }
    let owned = fs::read_to_string(path.join(FILE))
        .ok()
        .and_then(|text| written_by(&text))
        .is_some();
    if owned && claude == Some(Claude::Link) && only_the_skill_file(&path) {
        return Ok(());
    }
    check_owned(root, &mirror, contents).with_context(|| format!("Claude Code's copy of {skill}"))
}

/// Whether `path` is a copy of the skill install removes as a duplicate. One
/// the new skill goes inside then holds more than its own file, so it stays.
fn removed(root: &Path, skill: &str, path: &Path) -> bool {
    let Ok(path) = path.canonicalize() else {
        return false;
    };
    duplicates(root, skill).iter().any(|(other, removable)| {
        *removable && !skill.starts_with(&format!("{other}/")) && root.join(other).canonicalize().is_ok_and(|other| other == path)
    })
}
