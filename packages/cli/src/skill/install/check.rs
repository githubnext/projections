//! What `init` checks, writing nothing, before it writes anything: that
//! `install` can write the skill where it goes, and Claude Code's copy where it
//! keeps one, so an invocation init rejects leaves the working tree as it was.
//! Each check follows the decisions `install` and `claude::mirror` make.

use anyhow::{Context, Result, ensure};
use std::{
    fs, io,
    path::{Component, Path, PathBuf},
};

use super::{CLAUDE, Claude, FILE, Options, Plan, duplicates, only_the_skill_file, plan, real_directory, skills_directory};
use crate::skill::{NAME, written_by};

/// The symlinks one path's resolution follows before the system gives up (`MAXSYMLINKS`), each counted once, however
/// they nest: 40 on Linux, 32 on macOS and the BSDs (and fewer than Windows allows).
#[cfg(target_os = "linux")]
const MAX_SYMLINKS: usize = 40;
#[cfg(not(target_os = "linux"))]
const MAX_SYMLINKS: usize = 32;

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
        // A skill beside Claude Code's copy's file (`.claude/skills/projections/custom`) is no conflict; one under it is.
        let mirror_file = format!("{CLAUDE}/{NAME}/{FILE}");
        ensure!(
            !inside(&skill, &mirror_file),
            "--skills-dir must not be inside {mirror_file}, Claude Code's copy of the skill"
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

/// Whether `path` is inside `directory`, letter case aside: Windows and macOS take `.CLAUDE` and `.claude` for one
/// folder, so a path inside one only in case is inside there.
fn inside(path: &str, directory: &str) -> bool {
    path.to_lowercase().starts_with(&format!("{}/", directory.to_lowercase()))
}

/// Whether two resolved paths are one place: the same once both exist; else their deepest existing ancestors are one
/// directory and the rest of each, still to be made, is the same, in letter case too unless that directory's
/// filesystem ignores it.
fn same_place(one: &Path, other: &Path) -> bool {
    if let (Ok(one), Ok(other)) = (one.canonicalize(), other.canonicalize()) {
        return one == other;
    }
    let (Some((base, rest)), Some((other_base, other_rest))) = (existing(one), existing(other)) else {
        return false;
    };
    base == other_base && (rest == other_rest || (ignores_case(&base) && rest.to_lowercase() == other_rest.to_lowercase()))
}

/// `path`'s deepest ancestor that exists, canonical, and the rest of `path` below it.
fn existing(path: &Path) -> Option<(PathBuf, String)> {
    path.ancestors().find_map(|ancestor| {
        let base = ancestor.canonicalize().ok()?;
        Some((base, path.strip_prefix(ancestor).ok()?.to_string_lossy().into_owned()))
    })
}

/// Whether the filesystem holding `directory` (a canonical path) takes names that differ only in letter case for one:
/// whether `directory`, spelled with one of its names' case swapped, is `directory`. Where none of its names has a
/// letter, as the system usually does (Windows and macOS ignore case, Linux doesn't).
fn ignores_case(directory: &Path) -> bool {
    for ancestor in directory.ancestors() {
        let (Some(parent), Some(name)) = (ancestor.parent(), ancestor.file_name()) else {
            break;
        };
        let name = name.to_string_lossy();
        let swapped: String = name
            .chars()
            .map(|letter| {
                if letter.is_ascii_lowercase() {
                    letter.to_ascii_uppercase()
                } else {
                    letter.to_ascii_lowercase()
                }
            })
            .collect();
        if swapped != name {
            // A symlink by that name is another entry leading there (`REPO -> repo`), not the same name in other case.
            if fs::symlink_metadata(parent.join(&swapped)).is_ok_and(|metadata| metadata.is_symlink()) {
                return false;
            }
            let mut probe = parent.join(swapped);
            let below = directory.strip_prefix(ancestor).unwrap_or(Path::new(""));
            if !below.as_os_str().is_empty() {
                probe.push(below);
            }
            return probe.canonicalize().is_ok_and(|probe| probe == directory);
        }
    }
    cfg!(any(windows, target_os = "macos"))
}

/// Whether Claude Code will read `directory` once the skill is in it: it is
/// `.claude/skills`, or both lead to the same place. A `.claude/skills` that
/// will lead nowhere (a link through a directory that won't exist) isn't read,
/// so its copy is checked as install will make it. Where the skills directory's
/// place can't be told, it counts as yes, so nothing that would work is
/// rejected; a symlink loop, or more links than the system follows, is an
/// error, since install can't read through it either.
fn claude_reads(root: &Path, directory: &str) -> Result<bool> {
    if directory == CLAUDE {
        return Ok(true);
    }
    let Some(directory) = resolved(&root.join(directory), None)? else {
        return Ok(true);
    };
    // Install makes the skill's own directory, so a `..` that steps out of it resolves.
    let skill = directory.join(NAME);
    Ok(resolved(&root.join(CLAUDE), Some(&skill))?.is_some_and(|claude| same_place(&claude, &directory)))
}

/// A part of a path being resolved: where it starts (a root, with a Windows prefix), a step up, or a name.
enum Part {
    Start(PathBuf),
    Up,
    Name(std::ffi::OsString),
}

/// `path`'s parts, the start (a prefix and root) as one.
fn parts(path: &Path) -> Vec<Part> {
    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir => match parts.last_mut() {
                Some(Part::Start(start)) => start.push(component.as_os_str()),
                _ => parts.push(Part::Start(PathBuf::from(component.as_os_str()))),
            },
            Component::CurDir => {}
            Component::ParentDir => parts.push(Part::Up),
            Component::Normal(name) => parts.push(Part::Name(name.to_owned())),
        }
    }
    parts
}

/// Where `path` will lead once the directories missing from it are made,
/// following its symlinks as the system does, even ones that lead nowhere yet,
/// with one budget of links ([`MAX_SYMLINKS`]) for all of them. A `..` step
/// resolves only out of a directory that exists, or that install makes (an
/// ancestor of `created`, or `created` itself). `None` where it won't lead
/// anywhere (below a file, even by a `..` out of it); an error for a symlink loop or more links
/// than the system follows.
fn resolved(path: &Path, created: Option<&Path>) -> Result<Option<PathBuf>> {
    let mut pending: std::collections::VecDeque<Part> = parts(path).into();
    let mut budget = MAX_SYMLINKS;
    let mut current = PathBuf::new();
    // Once a name isn't there, nothing below it is yet, and none of it is a link.
    let mut missing = false;
    while let Some(part) = pending.pop_front() {
        match part {
            Part::Start(start) => {
                current = start;
                missing = false;
            }
            Part::Up if missing => {
                if !created.is_some_and(|created| created.starts_with(&current)) {
                    return Ok(None);
                }
                current.pop();
                missing = !current.exists();
            }
            Part::Up => {
                current.pop();
            }
            Part::Name(name) => {
                let next = current.join(&name);
                if missing {
                    current = next;
                    continue;
                }
                match fs::symlink_metadata(&next) {
                    Ok(metadata) if metadata.is_symlink() => {
                        budget = budget.checked_sub(1).with_context(|| {
                            format!(
                                "{} is a symlink loop, or leads through more links than the system follows",
                                path.display()
                            )
                        })?;
                        let target = fs::read_link(&next).with_context(|| format!("Cannot read {}", next.display()))?;
                        for part in parts(&target).into_iter().rev() {
                            pending.push_front(part);
                        }
                    }
                    // Nothing is below a file, not even a `..` out of it.
                    Ok(metadata) if !metadata.is_dir() && !pending.is_empty() => return Ok(None),
                    Ok(_) => current = next,
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {
                        missing = true;
                        current = next;
                    }
                    Err(error) if error.kind() == io::ErrorKind::NotADirectory => return Ok(None),
                    Err(error) => return Err(error).with_context(|| format!("Cannot read {}", next.display())),
                }
            }
        }
    }
    Ok(Some(current))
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
/// the new skill goes inside then holds more than its own file, so it stays. A
/// symlink at `path` itself stays too: install removes the copy it leads to,
/// not the link.
fn removed(root: &Path, skill: &str, path: &Path) -> bool {
    if fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_symlink()) {
        return false;
    }
    let Ok(path) = path.canonicalize() else {
        return false;
    };
    duplicates(root, skill)
        .iter()
        .any(|(other, removable)| *removable && !inside(skill, other) && root.join(other).canonicalize().is_ok_and(|other| other == path))
}
