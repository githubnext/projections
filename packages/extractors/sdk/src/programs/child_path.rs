//! The search path a bridge gives the program it starts without trust (a Python, Node or PHP built-in's, or the version
//! probe it runs first), which then runs other programs by name, such as the SDK's `git` reading a commit from Git
//! objects, or a version manager's shim its own tools: only the absolute directories outside the examined repository
//! ([`super::kept_directories`]), those holding the programs it names, found as [`super::search`] finds them, first.
//! Nothing the repository holds, and no relative directory, is ever searched.

use super::{executable, kept_directories, repository_directories, search};
use crate::{Context, Diagnostic, fail};
use anyhow::{Result, bail};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Git, which each language's SDK runs by name to read a commit from Git objects (`repository.mode` `git-objects`).
pub const GIT: &str = "git";

/// What a run reading a commit from Git objects fails with when no `git` is found on `PATH` outside the repository.
pub const GIT_NEEDED: &str = "Could not start git, which reading the revision needs: there is no git on PATH outside the repository";

/// The variable a bridge gives its program the absolute path of the Git found outside the repository in, which each
/// language's SDK starts Git by when it is set, so no lookup by name (one that searches the working directory first, as
/// Windows' does) ever chooses it. [`NO_GIT`] when the program runs Git by name and none was found: each SDK then fails
/// whatever needs Git, never running one by name. Unset, an SDK run another way finds `git` on `PATH`.
pub const GIT_VARIABLE: &str = "PROJECTIONS_GIT";

/// [`GIT_VARIABLE`]'s value when no Git was found outside the repository: a value no path is, and never empty, which
/// Windows may drop from an environment.
pub const NO_GIT: &str = "-";

/// The variable whose presence stops Windows' own lookup of a bare name (`CreateProcessW`, and libuv's from 1.48)
/// searching the working directory first: set for whatever else a bridge's program runs by name.
pub const NO_CURRENT_DIRECTORY: &str = "NoDefaultCurrentDirectoryInExePath";

/// The extensions a child on Windows finds a bare name with, in the order it tries them: Node's lookup tries `.com`
/// then `.exe`, and Windows' own (Python's and PHP's) `.exe` alone.
const WINDOWS_LOOKUP: [&str; 2] = ["com", "exe"];

/// What a run fails with when a program its program runs by name would be another file than the one found.
pub const UNSAFE_PATH: &str =
    "A program the built-in's program runs by name isn't safe to run from PATH: remove what the error names from PATH";

/// The search path a child program runs with: the variable's name and value, and the file each program it runs by
/// name was found as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChildPath {
    /// The variable's name: `PATH`, or on Windows the spelling the environment gave it (`Path`).
    pub name: String,
    /// The directories holding the programs found, in the order the given search path lists them, then the search path's
    /// other absolute directories outside the repository, in its order.
    pub value: String,
    found: Vec<(String, PathBuf)>,
    /// Whether the programs searched for included [`GIT`].
    git: bool,
}

impl ChildPath {
    /// The file `program` was found as, outside the repository: `None` when it wasn't, and then nothing of its name is
    /// on this search path.
    pub fn found(&self, program: &str) -> Option<&Path> {
        self.found.iter().find(|(name, _)| name == program).map(|(_, file)| file.as_path())
    }

    /// `environment` with this search path its only one: every other spelling of `PATH` removed, which on Windows names
    /// the same variable and elsewhere one no program's lookup reads. Over whatever `environment` held, a definition's
    /// grants too, [`GIT_VARIABLE`] is the Git found ([`GIT`]), [`NO_GIT`] when it was searched for and not found, and
    /// absent when it wasn't searched for; and [`NO_CURRENT_DIRECTORY`] is set.
    pub fn apply(&self, environment: &mut BTreeMap<String, String>) {
        environment.retain(|name, _| {
            ["PATH", GIT_VARIABLE, NO_CURRENT_DIRECTORY]
                .iter()
                .all(|replaced| !name.eq_ignore_ascii_case(replaced))
        });
        environment.insert(self.name.clone(), self.value.clone());
        environment.insert(NO_CURRENT_DIRECTORY.to_owned(), "1".to_owned());
        if self.git {
            let git = self
                .found(GIT)
                .map_or_else(|| NO_GIT.to_owned(), |git| git.to_string_lossy().into_owned());
            environment.insert(GIT_VARIABLE.to_owned(), git);
        }
    }
}

/// The name `environment` gives its search path ([`super::path_of`]): on `windows`, the last of its spellings in the
/// map's order, the one a child sees; elsewhere, and when it has none, `PATH`.
fn path_name(environment: &BTreeMap<String, String>, windows: bool) -> String {
    let spelled = environment.keys().rfind(|name| name.eq_ignore_ascii_case("PATH"));
    match spelled {
        Some(name) if windows => name.clone(),
        _ => "PATH".to_owned(),
    }
}

/// What a child given `environment` searches for programs it runs by name: the absolute directories of its search path
/// ([`super::path_of`]) outside `excluded` ([`kept_directories`]), those holding `programs` first, each found there as
/// [`search`] finds it (on `windows` only as an `.exe`), all in the search path's order. A program not found has no
/// directory of its own first. Fails when, from those directories, another file of a program's name would run first, as
/// the child's lookup finds one: on `windows` its name with `.com` or `.exe`, a link or a directory too, since Node tries
/// `.com` before `.exe`; elsewhere an executable one, such as a link into the repository beside another program.
pub fn child_path(environment: &BTreeMap<String, String>, programs: &[&str], excluded: &[&Path], windows: bool) -> Result<ChildPath> {
    let path = super::path_of(environment, windows).unwrap_or_default();
    let kept = kept_directories(&path, excluded, windows);
    let found: Vec<(String, PathBuf)> = programs
        .iter()
        .filter_map(|program| {
            let name = if windows { format!("{program}.exe") } else { (*program).to_owned() };
            let joined = std::env::join_paths(&kept).ok()?;
            search(&name, &joined, windows, Some(excluded)).map(|file| ((*program).to_owned(), file))
        })
        .collect();
    let holds = |directory: &Path| found.iter().any(|(_, file)| file.parent() == Some(directory));
    let mut directories: Vec<PathBuf> = Vec::new();
    for directory in kept.iter().filter(|directory| holds(directory)).chain(&kept) {
        if !directories.contains(directory) {
            directories.push(directory.clone());
        }
    }
    for program in programs {
        let first = first_on(program, &directories, windows);
        let checked = found.iter().find(|(name, _)| name == program).map(|(_, file)| file);
        match (first, checked) {
            (None, None) => {}
            (Some(first), Some(file)) if first == *file => {}
            (Some(first), Some(file)) => bail!(
                "{} would run in place of {}, which is outside the repository: remove it from PATH",
                first.display(),
                file.display()
            ),
            (Some(first), None) => bail!(
                "{} would run as {program}, which isn't on PATH outside the repository: remove it from PATH",
                first.display()
            ),
            (None, Some(file)) => bail!("{} isn't found from the directories kept on PATH", file.display()),
        }
    }
    let value = std::env::join_paths(&directories)?
        .into_string()
        .map_err(|_: OsString| anyhow::anyhow!("a directory on PATH isn't UTF-8"))?;
    Ok(ChildPath {
        name: path_name(environment, windows),
        value,
        found,
        git: programs.contains(&GIT),
    })
}

/// The first file of `program`'s name in `directories`, in order, as a child's lookup might take it: on `windows`
/// anything named it with `.com` or `.exe` (Node tries both, Windows' own lookup `.exe`), a link or a directory too;
/// elsewhere a file this process may run.
fn first_on(program: &str, directories: &[PathBuf], windows: bool) -> Option<PathBuf> {
    let names: Vec<String> = if windows {
        WINDOWS_LOOKUP.iter().map(|extension| format!("{program}.{extension}")).collect()
    } else {
        vec![program.to_owned()]
    };
    directories
        .iter()
        .flat_map(|directory| names.iter().map(move |name| directory.join(name)))
        .find(|candidate| {
            if windows {
                std::fs::symlink_metadata(candidate).is_ok()
            } else {
                candidate.is_file() && executable(candidate)
            }
        })
}

/// Gives `environment`, which a bridge starts its program (or that program's version probe) with, the search path that
/// program runs `programs` and anything else by name from ([`child_path`]), outside the examined repository
/// ([`repository_directories`]), as its only `PATH`; and the file each was found as. When the revision is read from Git objects and `programs` names [`GIT`], fails unless Git
/// was found, as the program's SDK would fail without it.
pub fn confine(cx: &Context, environment: &mut BTreeMap<String, String>, programs: &[&str]) -> Result<ChildPath> {
    let here = std::env::current_dir().ok();
    let directories = excluded_from(cx, here.as_deref());
    let excluded: Vec<&Path> = directories.iter().map(PathBuf::as_path).collect();
    let confined = child_path(environment, programs, &excluded, cfg!(windows))
        .map_err(|error| fail(UNSAFE_PATH, Some(Diagnostic::new(format!("{error:#}")))))?;
    if cx.mode() == "git-objects" && programs.contains(&GIT) && confined.found(GIT).is_none() {
        return Err(fail(
            GIT_NEEDED,
            Some(Diagnostic::new(format!(
                "`{}` reads a commit from Git objects with git, which wasn't found on PATH outside the repository; install Git on PATH, outside the repository",
                cx.extractor()
            ))),
        ));
    }
    confined.apply(environment);
    Ok(confined)
}

/// The directories [`confine`] finds nothing in: the examined repository's ([`repository_directories`]) and, as the SDK
/// finds its own Git, the checkout the directory `here` (where this process runs) is in, as Git finds it
/// ([`super::enclosing_checkout`]), which a commit read from Git objects may not name, such as one whose Git directory is
/// elsewhere (`git init --separate-git-dir`). The runner starts an extractor in the repository's checkout, wherever the
/// command was run from (`-C`), so `here` is in it. Only when a `.git` is at or above `here`: a directory in no checkout
/// (the user's home, say) holds no repository, and excluding it would pass over the machine's programs in it.
fn excluded_from(cx: &Context, here: Option<&Path>) -> Vec<PathBuf> {
    let mut excluded = repository_directories(cx);
    let in_checkout = |here: &Path| {
        here.ancestors()
            .any(|directory| std::fs::symlink_metadata(directory.join(".git")).is_ok())
    };
    if let Some(here) = here.filter(|here| in_checkout(here)) {
        let checkout = super::enclosing_checkout(here);
        excluded.extend(checkout.canonicalize().ok());
        excluded.push(checkout);
    }
    excluded
}

#[cfg(test)]
#[path = "child_path_tests.rs"]
mod tests;
