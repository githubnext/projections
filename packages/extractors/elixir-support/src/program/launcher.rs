//! Which Elixir runs a built-in's program: the machine's, never one the examined repository controls, such as a script
//! named `elixir` it puts on `PATH`. The launcher, and each program it runs by name, is found as the runner finds a
//! program it starts without trust ([`programs::search`]), so one in the repository, another place it holds code (its
//! other worktrees, its main checkout, its common Git directory) or a relative directory of `PATH` is passed over
//! ([`resolve`]).

use anyhow::{Result, bail};
use projections_extractor_sdk::programs;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The first file named `program` on `path` outside `repositories` (canonical directories), found as the runner finds a
/// program it starts without trust ([`programs::search`]): on Windows with each of [`programs::WINDOWS_EXTENSIONS`],
/// so `elixir.bat` is found for `elixir`; never in a relative directory of `path`, which names a different directory
/// from each place a program runs; nor in, or linking into, one of `repositories` or another place their repository
/// holds code (its other worktrees, its main checkout, its common Git directory). The file is an absolute path, so it is
/// the one that runs from any directory.
pub fn resolve(program: &str, path: Option<&str>, repositories: &[PathBuf]) -> Result<PathBuf> {
    let excluded: Vec<&Path> = repositories.iter().map(PathBuf::as_path).collect();
    let path = OsStr::new(path.unwrap_or_default());
    if let Some(file) = programs::search(program, path, cfg!(windows), Some(&excluded)) {
        return Ok(file);
    }
    // Why not: one of its name in an absolute directory of `path` is inside, else there is none. Excluding nothing
    // still searches absolute directories alone, never the working directory an empty entry names.
    match programs::search(program, path, cfg!(windows), Some(&[])) {
        Some(file) => bail!(
            "{program} is on PATH only inside the repository ({}), which controls what it runs",
            file.display()
        ),
        None => bail!("{program} isn't on PATH"),
    }
}

/// The search path the machine's Elixir runs with: the absolute directories, in `path`'s order, of the first file named
/// each of `programs` outside `repositories` ([`resolve`]), so each program the launcher scripts and the program run by
/// name is one checked here and no other directory of `path` is searched. A program found only inside has no directory
/// on it. Fails when, from those directories, another file of a program's name would run first: one linking into a
/// repository beside another program's.
pub fn search_path(programs: &[&str], path: Option<&str>, repositories: &[PathBuf]) -> Result<String> {
    let resolved: Vec<(&str, PathBuf)> = programs
        .iter()
        .filter_map(|program| resolve(program, path, repositories).ok().map(|file| (*program, file)))
        .collect();
    let mut directories: Vec<PathBuf> = Vec::new();
    for directory in std::env::split_paths(path.unwrap_or_default()).filter(|directory| directory.is_absolute()) {
        let holds = resolved.iter().any(|(_, file)| file.parent() == Some(directory.as_path()));
        if holds && !directories.contains(&directory) {
            directories.push(directory);
        }
    }
    let joined = std::env::join_paths(&directories)?
        .into_string()
        .map_err(|_| anyhow::anyhow!("a directory on PATH isn't UTF-8"))?;
    let joined = projections_extractor_sdk::programs::or_no_search_path(joined);
    // Every program, found or not: one the repository holds beside another's mustn't run in its place.
    for program in programs {
        let first = first_on(program, &joined);
        let checked = resolved.iter().find(|(name, _)| name == program).map(|(_, file)| file);
        match (first, checked) {
            (None, None) => {}
            (Some(first), Some(file)) if first == *file => {}
            (Some(first), Some(file)) => bail!(
                "{} would run in place of {}, which is outside the repository: remove it from PATH",
                first.display(),
                file.display()
            ),
            (Some(first), None) => bail!(
                "{} would run as {program}, which is on PATH only inside the repository: remove it from PATH",
                first.display()
            ),
            (None, Some(file)) => bail!("{} isn't found from the directories kept on PATH", file.display()),
        }
    }
    Ok(joined)
}

/// The extensions a program's name takes on Windows, in the order Windows tries them (`PATHEXT`, which the program runs
/// with, pinned to them): [`programs::WINDOWS_EXTENSIONS`], which [`resolve`] finds a program with, as `PATHEXT` spells
/// them, so `elixir.bat` and `erl.exe` run the files found.
pub const WINDOWS_EXTENSIONS: [&str; 4] = [".COM", ".EXE", ".BAT", ".CMD"];

/// The names `program` is found by: on Windows, a bare name with each of [`WINDOWS_EXTENSIONS`], in order, as `cmd.exe`
/// finds one (`reg`), and a name with an extension as it is (`erl.exe`, which `elixir.bat` runs by that name); elsewhere,
/// its own.
fn names(program: &str, windows: bool) -> Vec<String> {
    if windows && programs::is_bare(program) {
        WINDOWS_EXTENSIONS
            .iter()
            .map(|extension| format!("{program}{}", extension.to_lowercase()))
            .collect()
    } else {
        vec![program.to_owned()]
    }
}

/// The file `program` runs as from `path`'s absolute directories (all it holds, but for the working directory an empty
/// `path` names), as the child's own lookup finds it: on Windows, the first file of its
/// [`names`] in `path`'s directories, in order (each directory's in the names' order), as `cmd.exe` takes any file; elsewhere,
/// the first this process may start ([`programs::search`]), as the system's lookup passes over one it can't.
fn first_on(program: &str, path: &str) -> Option<PathBuf> {
    if !cfg!(windows) {
        return programs::search(program, OsStr::new(path), false, Some(&[]));
    }
    let names = names(program, true);
    std::env::split_paths(path)
        .filter(|directory| directory.is_absolute())
        .flat_map(|directory| names.iter().map(move |name| directory.join(name)))
        .find(|candidate| candidate.is_file())
}

#[cfg(test)]
mod tests {
    use super::super::ERL;
    use super::*;
    use std::fs;

    /// A script named for `program` in `directory` that may run.
    fn script(directory: &Path, program: &str) -> PathBuf {
        let file = directory.join(if cfg!(windows) && programs::is_bare(program) {
            format!("{program}.bat")
        } else {
            program.to_owned()
        });
        fs::write(&file, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        }
        file
    }

    #[test]
    fn an_elixir_inside_the_repository_is_passed_over() {
        let scratch = tempfile::tempdir().unwrap();
        let repository = scratch.path().join("repository");
        let tools = scratch.path().join("tools");
        fs::create_dir_all(repository.join("bin")).unwrap();
        fs::create_dir_all(&tools).unwrap();
        script(&repository.join("bin"), "elixir");
        let machine = script(&tools, "elixir");
        let repositories = [repository.canonicalize().unwrap()];
        let path = std::env::join_paths([repository.join("bin"), tools.clone()]).unwrap();
        assert_eq!(resolve("elixir", path.to_str(), &repositories).unwrap(), machine);
        let only = std::env::join_paths([repository.join("bin")]).unwrap();
        assert!(resolve("elixir", only.to_str(), &repositories).is_err());
        assert!(resolve("elixir9", path.to_str(), &repositories).is_err());
        // A link outside the repository to an Elixir inside it is passed over too.
        #[cfg(unix)]
        {
            let elsewhere = scratch.path().join("elsewhere");
            fs::create_dir_all(&elsewhere).unwrap();
            std::os::unix::fs::symlink(repository.join("bin/elixir"), elsewhere.join("elixir")).unwrap();
            let outside = std::env::join_paths([elsewhere]).unwrap();
            assert!(resolve("elixir", outside.to_str(), &repositories).is_err());
        }
    }

    #[test]
    fn the_search_path_holds_only_the_directories_of_the_programs_found_outside_the_repository() {
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path().canonicalize().unwrap();
        let repository = base.join("repository");
        let (erlang, git, other) = (base.join("erlang"), base.join("git"), base.join("other"));
        for directory in [repository.join("bin"), erlang.clone(), git.clone(), other.clone()] {
            fs::create_dir_all(directory).unwrap();
        }
        // The repository's `erl` comes first on PATH, and a directory with neither program is on it too.
        script(&repository.join("bin"), "erl");
        script(&erlang, "erl");
        script(&git, "git");
        script(&other, "make");
        let repositories = [repository.clone()];
        let path = std::env::join_paths([repository.join("bin"), other, git.clone(), erlang.clone()]).unwrap();
        let searched = search_path(&["erl", "git", "absent"], path.to_str(), &repositories).unwrap();
        assert_eq!(searched, std::env::join_paths([git, erlang]).unwrap().into_string().unwrap());
        // Without a PATH, nothing is searched.
        assert_eq!(
            search_path(&["erl"], None, &repositories).unwrap(),
            projections_extractor_sdk::programs::NO_SEARCH_PATH
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_search_path_fails_when_a_link_into_the_repository_would_run_first() {
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path().canonicalize().unwrap();
        let repository = base.join("repository");
        let (shared, erlang) = (base.join("shared"), base.join("erlang"));
        for directory in [repository.join("bin"), shared.clone(), erlang.clone()] {
            fs::create_dir_all(directory).unwrap();
        }
        // `shared` holds the machine's `git` and a link to the repository's `erl`, which `erl` would find first.
        script(&shared, "git");
        script(&repository.join("bin"), "erl");
        std::os::unix::fs::symlink(repository.join("bin/erl"), shared.join("erl")).unwrap();
        script(&erlang, "erl");
        let path = std::env::join_paths([shared, erlang]).unwrap();
        let error = search_path(&["erl", "git"], path.to_str(), &[repository]).unwrap_err();
        assert!(format!("{error:#}").contains("would run in place of"), "{error:#}");
    }

    // A file of a program's name this process may not start, though it has an execute bit, is passed over by the check
    // as the system's lookup passes over it, so the one found after it runs.
    #[cfg(unix)]
    #[test]
    fn the_search_path_passes_over_a_program_this_process_may_not_start() {
        use std::os::unix::fs::PermissionsExt;
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path().canonicalize().unwrap();
        let (shared, erlang) = (base.join("shared"), base.join("erlang"));
        for directory in [shared.clone(), erlang.clone()] {
            fs::create_dir_all(directory).unwrap();
        }
        // `shared` holds the machine's `git` and an `erl` only its group may run.
        script(&shared, "git");
        let blocked = script(&shared, "erl");
        fs::set_permissions(&blocked, fs::Permissions::from_mode(0o010)).unwrap();
        let machine = script(&erlang, "erl");
        // As root, any execute bit lets a file run, and there is nothing to pass over.
        if std::process::Command::new(&blocked).status().is_ok() {
            return;
        }
        let path = std::env::join_paths([shared.clone(), erlang.clone()]).unwrap();
        assert_eq!(resolve("erl", path.to_str(), &[]).unwrap(), machine);
        let searched = search_path(&["erl", "git"], path.to_str(), &[]).unwrap();
        assert_eq!(searched, std::env::join_paths([shared, erlang]).unwrap().into_string().unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn the_search_path_fails_when_a_link_into_the_repository_is_the_only_one_of_its_name() {
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path().canonicalize().unwrap();
        let repository = base.join("repository");
        let shared = base.join("shared");
        for directory in [repository.join("bin"), shared.clone()] {
            fs::create_dir_all(directory).unwrap();
        }
        // `shared` holds the machine's `git` and a link to the repository's `erl`, and no other `erl` is on PATH.
        script(&shared, "git");
        script(&repository.join("bin"), "erl");
        std::os::unix::fs::symlink(repository.join("bin/erl"), shared.join("erl")).unwrap();
        let path = std::env::join_paths([shared]).unwrap();
        let error = search_path(&["erl", "git"], path.to_str(), &[repository]).unwrap_err();
        assert!(format!("{error:#}").contains("on PATH only inside the repository"), "{error:#}");
    }

    #[test]
    fn on_windows_a_program_is_found_with_each_extension_in_the_order_windows_tries_them() {
        assert_eq!(names("erl", true), ["erl.com", "erl.exe", "erl.bat", "erl.cmd"]);
        assert_eq!(names("erl", false), ["erl"]);
        // A name with an extension is looked up as it is, as `cmd.exe` runs `erl.exe` for `elixir.bat`.
        assert_eq!(names("erl.exe", true), ["erl.exe"]);
        // The order the program's own lookup tries is the one its launcher and programs were found by.
        let found: Vec<String> = programs::WINDOWS_EXTENSIONS
            .iter()
            .map(|extension| format!("erl.{extension}"))
            .collect();
        assert_eq!(names("erl", true), found);
    }

    // A relative directory of PATH is never searched, though it names a directory outside the repository: it names a
    // different directory from each place a program runs.
    #[cfg(unix)]
    #[test]
    fn a_relative_path_entry_is_passed_over_even_when_it_names_a_directory_outside_the_repository() {
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path().canonicalize().unwrap();
        let (repository, tools) = (base.join("repository"), base.join("tools"));
        fs::create_dir_all(&repository).unwrap();
        fs::create_dir_all(&tools).unwrap();
        let machine = script(&tools, "elixir");
        let here = std::env::current_dir().unwrap().canonicalize().unwrap();
        let mut relative = PathBuf::new();
        for _ in here.components().skip(1) {
            relative.push("..");
        }
        let relative = relative.join(tools.strip_prefix("/").unwrap());
        assert!(relative.is_relative() && relative.join("elixir").is_file());
        let repositories = [repository];
        let error = resolve("elixir", relative.to_str(), &repositories).unwrap_err();
        assert_eq!(format!("{error:#}"), "elixir isn't on PATH");
        assert_eq!(
            search_path(&["elixir"], relative.to_str(), &repositories).unwrap(),
            programs::NO_SEARCH_PATH
        );
        assert_eq!(resolve("elixir", tools.to_str(), &repositories).unwrap(), machine);
    }

    // A PATH with no absolute directory finds nothing, though the working directory, which an empty or relative entry
    // names, holds a program of the name; and nothing would run in its place.
    #[test]
    fn a_program_in_the_working_directory_isnt_on_a_path_with_no_absolute_directory() {
        struct Planted(PathBuf);
        impl Drop for Planted {
            fn drop(&mut self) {
                let _ = fs::remove_file(&self.0);
            }
        }
        let name = format!("plantedprogram{}", std::process::id());
        let _planted = Planted(script(&std::env::current_dir().unwrap(), &name));
        for path in [None, Some(""), Some(".")] {
            let error = resolve(&name, path, &[]).unwrap_err();
            assert_eq!(format!("{error:#}"), format!("{name} isn't on PATH"), "{path:?}");
            assert_eq!(search_path(&[&name], path, &[]).unwrap(), programs::NO_SEARCH_PATH, "{path:?}");
        }
    }

    /// Runs `git` in `directory` with no system or global configuration.
    fn git(directory: &Path, arguments: &[&OsStr]) {
        let output = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"])
            .args(arguments)
            .current_dir(directory)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" })
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    }

    /// A repository's main checkout and a linked worktree of it (`git worktree add`), each holding an `elixir` and an
    /// `erl` in its `bin`, and the machine's in `tools`: the scratch directory, the main checkout, the linked worktree,
    /// `tools` and the machine's `elixir`, each without Windows' `\\?\` prefix, which Git refuses.
    fn worktrees() -> (tempfile::TempDir, PathBuf, PathBuf, PathBuf, PathBuf) {
        let scratch = tempfile::tempdir().unwrap();
        let base = projections_extractor_sdk::canonical(scratch.path()).unwrap();
        let (main, linked, tools) = (base.join("main"), base.join("linked"), base.join("tools"));
        fs::create_dir_all(&main).unwrap();
        fs::write(main.join("notes.txt"), "notes\n").unwrap();
        git(&main, &["init".as_ref(), "-q".as_ref()]);
        git(&main, &["add".as_ref(), "-A".as_ref()]);
        git(&main, &["commit".as_ref(), "-qm".as_ref(), "one".as_ref()]);
        git(&main, &["worktree".as_ref(), "add".as_ref(), "-q".as_ref(), linked.as_os_str()]);
        for directory in [main.join("bin"), linked.join("bin"), tools.clone()] {
            fs::create_dir_all(&directory).unwrap();
            script(&directory, ERL);
        }
        script(&main.join("bin"), "elixir");
        script(&linked.join("bin"), "elixir");
        let machine = script(&tools, "elixir");
        (scratch, main, linked, tools, machine)
    }

    // A sibling linked worktree is the repository's as much as the checkout examined, though it isn't under it.
    #[test]
    fn an_elixir_in_a_sibling_linked_worktree_is_passed_over() {
        let (_scratch, main, linked, tools, machine) = worktrees();
        let path = std::env::join_paths([linked.join("bin"), tools.clone()]).unwrap();
        let examined = [main.canonicalize().unwrap()];
        assert_eq!(resolve("elixir", path.to_str(), &examined).unwrap(), machine);
        let searched = search_path(&[ERL], path.to_str(), &examined).unwrap();
        assert_eq!(searched, tools.to_string_lossy());
    }

    // The main checkout is the repository's as much as the linked worktree examined, though it isn't under it.
    #[test]
    fn an_elixir_in_the_main_checkout_is_passed_over_from_a_linked_worktree() {
        let (_scratch, main, linked, tools, machine) = worktrees();
        let path = std::env::join_paths([main.join("bin"), tools.clone()]).unwrap();
        let examined = [linked.canonicalize().unwrap()];
        assert_eq!(resolve("elixir", path.to_str(), &examined).unwrap(), machine);
        let searched = search_path(&[ERL], path.to_str(), &examined).unwrap();
        assert_eq!(searched, tools.to_string_lossy());
    }

    // `elixir.bat` runs `erl.exe` by that name: an `erl.com` before it in the same directory, which `PATHEXT` would find
    // first for `erl`, is neither what is approved nor what the check takes for what runs.
    #[cfg(windows)]
    #[test]
    fn on_windows_erl_is_checked_as_the_erl_exe_elixir_runs() {
        let scratch = tempfile::tempdir().unwrap();
        let tools = projections_extractor_sdk::canonical(scratch.path()).unwrap().join("tools");
        fs::create_dir_all(&tools).unwrap();
        fs::write(tools.join("erl.com"), "").unwrap();
        fs::write(tools.join("erl.exe"), "").unwrap();
        let path = std::env::join_paths([tools.clone()]).unwrap();
        assert_eq!(resolve(ERL, path.to_str(), &[]).unwrap(), tools.join("erl.exe"));
        let searched = search_path(&[ERL], path.to_str(), &[]).unwrap();
        assert_eq!(searched, tools.to_string_lossy());
    }
}
