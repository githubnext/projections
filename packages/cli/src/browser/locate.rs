//! Finding the installed browser.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use projections_extractor_sdk::programs;

use anyhow::{Context, Result, ensure};

/// Executable names searched on `PATH`, most specific first.
const PATH_NAMES: &[&str] = if cfg!(windows) {
    &["chrome.exe", "msedge.exe", "chromium.exe"]
} else {
    &[
        "google-chrome",
        "google-chrome-stable",
        "chromium",
        "chromium-browser",
        "microsoft-edge",
        "microsoft-edge-stable",
        "msedge",
        "chrome",
    ]
};

/// Standard install locations outside `PATH`.
fn installed_locations() -> Vec<PathBuf> {
    let mut locations = Vec::new();
    if cfg!(target_os = "macos") {
        let applications = [
            "Google Chrome.app/Contents/MacOS/Google Chrome",
            "Chromium.app/Contents/MacOS/Chromium",
            "Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing",
        ];
        let mut roots = vec![PathBuf::from("/Applications")];
        if let Some(home) = std::env::var_os("HOME") {
            roots.push(PathBuf::from(home).join("Applications"));
        }
        for root in roots {
            for application in applications {
                locations.push(root.join(application));
            }
        }
    } else if cfg!(windows) {
        let suffixes = [
            "Google\\Chrome\\Application\\chrome.exe",
            "Microsoft\\Edge\\Application\\msedge.exe",
            "Chromium\\Application\\chrome.exe",
        ];
        for variable in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            if let Some(root) = std::env::var_os(variable) {
                for suffix in suffixes {
                    locations.push(PathBuf::from(&root).join(suffix));
                }
            }
        }
    } else {
        for path in [
            "/opt/google/chrome/chrome",
            "/opt/microsoft/msedge/msedge",
            "/usr/lib/chromium/chromium",
            "/snap/bin/chromium",
        ] {
            locations.push(PathBuf::from(path));
        }
    }
    locations
}

fn executable(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    metadata.is_file()
}

/// The directory the command examines (`-C`), which the browser is never found in ([`examining`]).
static EXAMINED: OnceLock<PathBuf> = OnceLock::new();

/// Records `directory` as the one the command examines (`-C`, which the CLI never changes to): a browser on `PATH` is
/// never found in its checkout or another checkout of its repository, wherever the CLI runs from.
pub fn examining(directory: &Path) {
    let _ = EXAMINED.set(directory.to_path_buf());
}

/// The nearest directory at or above `directory` that is a Git directory itself, as a bare repository is: one holding a
/// `HEAD` file and `objects` and `refs` directories. Taking one Git wouldn't only excludes more.
fn enclosing_git_directory(directory: &Path) -> Option<&Path> {
    directory
        .ancestors()
        .find(|above| above.join("HEAD").is_file() && above.join("objects").is_dir() && above.join("refs").is_dir())
}

/// The checkouts a browser on `PATH` is never found in: the one the CLI runs in (`here`) and the one it examines
/// (`examined`, `-C`), each as named and with its links resolved, only when a `.git` is at or above it, as an extractor keeps out of the checkout it runs in
/// ([`programs::repository_directories`]), or, in no checkout, the Git directory at or above it (a bare repository). A
/// directory in neither (`/`, a home directory) holds no repository, and excluding it would pass over the machine's
/// browser in it. The search adds each one's other checkouts, a bare repository's worktrees too.
fn excluded_checkouts(here: Option<&Path>, examined: Option<&Path>) -> Vec<PathBuf> {
    let in_checkout = |directory: &Path| {
        directory
            .ancestors()
            .any(|above| std::fs::symlink_metadata(above.join(".git")).is_ok())
    };
    let mut checkouts: Vec<PathBuf> = Vec::new();
    // As named and with its links resolved: a link into a checkout has no `.git` above it as named.
    let named = [here, examined].into_iter().flatten();
    let resolved: Vec<PathBuf> = named.clone().filter_map(|directory| directory.canonicalize().ok()).collect();
    for directory in named.chain(resolved.iter().map(PathBuf::as_path)) {
        let checkout = if in_checkout(directory) {
            programs::enclosing_checkout(directory)
        } else if let Some(git) = enclosing_git_directory(directory) {
            git.to_path_buf()
        } else {
            continue;
        };
        if !checkouts.contains(&checkout) {
            checkouts.push(checkout);
        }
    }
    checkouts
}

/// The first of [`PATH_NAMES`] in the directories of `path`, in their order, as the runner finds a program it starts
/// without `--trust` ([`programs::search`]): only in absolute directories (never a relative or empty one, which names
/// wherever the CLI runs), by its absolute path, and never in, or linking into, one of `excluded` (the checkouts the CLI
/// runs in and examines, [`excluded_checkouts`]) or another checkout of their repository, so the repository being shown can't choose the browser that renders
/// it.
fn on_path(path: &OsStr, excluded: &[&Path]) -> Option<PathBuf> {
    programs::kept_directories(path, excluded, cfg!(windows))
        .into_iter()
        .flat_map(|directory| PATH_NAMES.iter().map(move |name| directory.join(name)))
        .find(|candidate| programs::admissible(candidate, excluded))
}

/// Finds the browser: `explicit` (`--browser`), else `PROJECTIONS_BROWSER`,
/// else Chrome, Chromium or Edge on `PATH`, outside the checkouts the CLI runs in and examines ([`on_path`]), or in a
/// standard install location.
pub fn find(explicit: Option<&Path>) -> Result<PathBuf> {
    if let Some(path) = explicit {
        ensure!(executable(path), "--browser {} is not an executable file", path.display());
        return Ok(path.to_owned());
    }
    if let Some(value) = std::env::var_os("PROJECTIONS_BROWSER").filter(|value| !value.is_empty()) {
        let path = PathBuf::from(value);
        ensure!(
            executable(&path),
            "PROJECTIONS_BROWSER={} is not an executable file",
            path.display()
        );
        return Ok(path);
    }
    if let Some(path) = std::env::var_os("PATH") {
        let checkouts = excluded_checkouts(std::env::current_dir().ok().as_deref(), EXAMINED.get().map(PathBuf::as_path));
        let excluded: Vec<&Path> = checkouts.iter().map(PathBuf::as_path).collect();
        if let Some(found) = on_path(&path, &excluded) {
            return Ok(found);
        }
    }
    installed_locations()
        .into_iter()
        .find(|candidate| executable(candidate))
        .context(
            "No Chrome, Chromium or Microsoft Edge was found. Install one, or name its executable with --browser <PATH> (or the PROJECTIONS_BROWSER environment variable)",
        )
}

#[cfg(all(test, unix))]
mod tests {
    use super::{excluded_checkouts, on_path};
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    /// A browser named `chromium` in `directory`, which may run.
    fn browser(directory: &Path) -> std::path::PathBuf {
        fs::create_dir_all(directory).unwrap();
        let file = directory.join("chromium");
        fs::write(&file, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        file
    }

    /// A directory Git takes for a checkout's top.
    fn checkout_in(checkout: &Path) {
        fs::create_dir_all(checkout.join(".git").join("objects")).unwrap();
        fs::create_dir_all(checkout.join(".git").join("refs")).unwrap();
        fs::write(checkout.join(".git").join("HEAD"), "ref: refs/heads/main\n").unwrap();
    }

    #[test]
    fn a_browser_on_path_is_found_as_the_runner_finds_a_program_never_in_the_checkout() {
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path().canonicalize().unwrap();
        let checkout = base.join("checkout");
        checkout_in(&checkout);
        browser(&checkout.join("bin"));
        let machine = browser(&base.join("machine"));
        // A link outside the checkout to the checkout's browser.
        fs::create_dir_all(base.join("linked")).unwrap();
        std::os::unix::fs::symlink(checkout.join("bin").join("chromium"), base.join("linked").join("chromium")).unwrap();
        let excluded = [checkout.as_path()];
        // The checkout's own, a link into it, a relative directory and an empty entry come first; all are passed over.
        let path = std::env::join_paths([
            checkout.join("bin"),
            base.join("linked"),
            "bin".into(),
            "".into(),
            base.join("machine"),
        ])
        .unwrap();
        assert_eq!(on_path(&path, &excluded), Some(machine));
        let only = std::env::join_paths([checkout.join("bin"), base.join("linked"), "bin".into()]).unwrap();
        assert_eq!(on_path(&only, &excluded), None);
    }

    // `-C` names the repository examined, which the CLI never changes to: run from elsewhere, its checkout is kept out.
    #[test]
    fn the_repository_examined_with_dash_c_is_excluded_wherever_the_cli_runs() {
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path().canonicalize().unwrap();
        let (elsewhere, repository) = (base.join("elsewhere"), base.join("repository"));
        fs::create_dir_all(&elsewhere).unwrap();
        checkout_in(&repository);
        browser(&repository.join("bin"));
        let machine = browser(&base.join("machine"));
        let checkouts = excluded_checkouts(Some(&elsewhere), Some(&repository.join("bin")));
        assert_eq!(checkouts, std::slice::from_ref(&repository));
        let excluded: Vec<&Path> = checkouts.iter().map(|checkout| checkout.as_path()).collect();
        let path = std::env::join_paths([repository.join("bin"), base.join("machine")]).unwrap();
        assert_eq!(on_path(&path, &excluded), Some(machine));
    }

    // A `-C` that reaches the repository through a link (`~/work`, linking to a checkout) excludes the checkout it
    // leads to, though no `.git` is above the link as named.
    #[test]
    fn a_link_into_the_repository_examined_excludes_its_checkout() {
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path().canonicalize().unwrap();
        let (elsewhere, repository) = (base.join("elsewhere"), base.join("repository"));
        fs::create_dir_all(&elsewhere).unwrap();
        checkout_in(&repository);
        browser(&repository.join("bin"));
        let machine = browser(&base.join("machine"));
        std::os::unix::fs::symlink(&repository, base.join("work")).unwrap();
        let checkouts = excluded_checkouts(Some(&elsewhere), Some(&base.join("work").join("bin")));
        assert_eq!(checkouts, std::slice::from_ref(&repository));
        let excluded: Vec<&Path> = checkouts.iter().map(|checkout| checkout.as_path()).collect();
        let path = std::env::join_paths([base.join("work").join("bin"), base.join("machine")]).unwrap();
        assert_eq!(on_path(&path, &excluded), Some(machine));
    }

    // `-C` may name a bare repository, which has no `.git` above it: it is kept out, and so are its worktrees.
    #[test]
    fn a_bare_repository_examined_with_dash_c_and_its_worktrees_are_excluded() {
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path().canonicalize().unwrap();
        let (elsewhere, bare, worktree) = (base.join("elsewhere"), base.join("repository.git"), base.join("worktree"));
        fs::create_dir_all(&elsewhere).unwrap();
        let git = |arguments: &[&std::ffi::OsStr]| {
            let output = std::process::Command::new("git")
                .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
                .args(arguments)
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
        };
        git(&["init".as_ref(), "-q".as_ref(), "--bare".as_ref(), bare.as_os_str()]);
        let git_dir = format!("--git-dir={}", bare.display());
        git(&[
            git_dir.as_ref(),
            "worktree".as_ref(),
            "add".as_ref(),
            "-q".as_ref(),
            "--orphan".as_ref(),
            worktree.as_os_str(),
        ]);
        browser(&bare.join("bin"));
        browser(&worktree.join("bin"));
        let machine = browser(&base.join("machine"));
        let checkouts = excluded_checkouts(Some(&elsewhere), Some(&bare));
        assert_eq!(checkouts, std::slice::from_ref(&bare));
        let excluded: Vec<&Path> = checkouts.iter().map(|checkout| checkout.as_path()).collect();
        let path = std::env::join_paths([bare.join("bin"), worktree.join("bin"), base.join("machine")]).unwrap();
        assert_eq!(on_path(&path, &excluded), Some(machine));
    }

    // Run from `/` or a home directory, in no checkout, nothing is excluded: a browser in `/usr/bin`, or `~/bin`, is
    // found.
    #[test]
    fn a_directory_in_no_checkout_excludes_nothing() {
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path().canonicalize().unwrap();
        let home = base.join("home");
        fs::create_dir_all(&home).unwrap();
        let machine = browser(&home.join("bin"));
        let path = std::env::join_paths([home.join("bin")]).unwrap();
        for (here, examined) in [(Path::new("/"), None), (home.as_path(), Some(home.as_path()))] {
            let checkouts = excluded_checkouts(Some(here), examined);
            assert!(checkouts.is_empty(), "{checkouts:?}");
            let excluded: Vec<&Path> = checkouts.iter().map(|checkout| checkout.as_path()).collect();
            assert_eq!(on_path(&path, &excluded), Some(machine.clone()));
        }
        // Excluding the directory itself, as when it was taken for a checkout, would pass over every one below it.
        assert_eq!(on_path(&path, &[Path::new("/")]), None);
    }
}
