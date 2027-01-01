//! Which interpreter parses the sources. It runs isolated and imports only its standard library. Every interpreter is
//! resolved to the file it runs on `PATH` before it runs ([`resolve`]). `projections doctor` and `explore` resolve the
//! interpreter they ask for its version the same way.

pub use crate::constants::DEFAULT_LAUNCHERS;

use anyhow::{Result, bail};
use std::path::{Path, PathBuf};

/// The interpreter file `program` names: an absolute path as it is, or the first `program` in an absolute directory of
/// `path` (a relative one names a directory from wherever the caller runs, so it is passed over). A relative path with
/// a separator (`.venv/bin/python`) names a file from wherever the caller runs, so it is refused without looking.
pub fn resolve(program: &str, path: Option<&str>) -> Result<PathBuf> {
    let named = Path::new(program);
    if named.is_absolute() {
        return Ok(named.to_path_buf());
    }
    if program.contains(['/', '\\']) {
        bail!("{program} is a relative path; name an interpreter on PATH (python3.12) or by its absolute path");
    }
    match on_path(program, path).into_iter().next() {
        Some(file) => Ok(file),
        None => bail!("{program} isn't on PATH"),
    }
}

/// Every file named `program` (or, on Windows, `program.exe`) in the absolute directories of `path`, in order.
fn on_path(program: &str, path: Option<&str>) -> Vec<PathBuf> {
    let mut names = vec![program.to_owned()];
    let executable = format!("{program}{}", std::env::consts::EXE_SUFFIX);
    if executable != program {
        names.push(executable);
    }
    let Some(path) = path else {
        return Vec::new();
    };
    std::env::split_paths(path)
        .filter(|directory| directory.is_absolute())
        .flat_map(|directory| names.iter().map(move |name| directory.join(name)))
        .filter(|candidate| candidate.is_file())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn an_interpreter_is_found_on_path_or_named_absolutely_never_by_a_relative_path() {
        let scratch = std::env::temp_dir().join(format!("python-public-api-interpreter-{}", std::process::id()));
        let (first, tools) = (scratch.join("first"), scratch.join("tools"));
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&tools).unwrap();
        fs::write(first.join("python3"), "#!/bin/sh\n").unwrap();
        fs::write(tools.join("python3"), "#!/bin/sh\n").unwrap();
        let path = std::env::join_paths([first.clone(), tools.clone()]).unwrap();
        let path = path.to_str();
        assert_eq!(resolve("python3", path).unwrap(), first.join("python3"));
        let named = tools.join("python3");
        assert_eq!(resolve(named.to_str().unwrap(), None).unwrap(), named);
        assert!(resolve("bin/python3", path).is_err());
        assert!(resolve("python9", path).is_err());
        // A relative directory on PATH, which names a directory from wherever the caller runs, is passed over, even
        // one that names the machine's from here.
        #[cfg(unix)]
        {
            let up = "../".repeat(std::env::current_dir().unwrap().components().count() - 1);
            let relative = format!(
                "{up}{}",
                tools.canonicalize().unwrap().display().to_string().trim_start_matches('/')
            );
            assert!(Path::new(&relative).join("python3").is_file());
            assert!(resolve("python3", Some(&relative)).is_err());
        }
        fs::remove_dir_all(&scratch).unwrap();
    }
}
