//! Finding the installed browser.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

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

/// The first of [`PATH_NAMES`] in the directories of `path`, in their order, as the runner finds a program it starts:
/// only in absolute directories (never a relative or empty one, which names wherever the CLI runs), by its absolute
/// path.
fn on_path(path: &OsStr) -> Option<PathBuf> {
    std::env::split_paths(path)
        .filter(|directory| directory.is_absolute())
        .flat_map(|directory| PATH_NAMES.iter().map(move |name| directory.join(name)))
        .find(|candidate| executable(candidate))
}

/// Finds the browser: `explicit` (`--browser`), else `PROJECTIONS_BROWSER`,
/// else Chrome, Chromium or Edge on `PATH` ([`on_path`]), or in a standard install location.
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
    if let Some(found) = std::env::var_os("PATH").and_then(|path| on_path(&path)) {
        return Ok(found);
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
    use super::on_path;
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

    #[test]
    fn a_browser_on_path_is_the_first_in_an_absolute_directory() {
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path().canonicalize().unwrap();
        let checkout = browser(&base.join("checkout").join("bin"));
        browser(&base.join("machine"));
        // A relative directory and an empty entry are passed over; the first absolute directory holding one is taken.
        let path = std::env::join_paths(["bin".into(), "".into(), base.join("checkout").join("bin"), base.join("machine")]).unwrap();
        assert_eq!(on_path(&path), Some(checkout));
        assert_eq!(on_path(&std::env::join_paths(["bin"]).unwrap()), None);
    }
}
