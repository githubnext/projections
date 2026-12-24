//! The variables every tool an extractor runs receives from the extractor's own environment, without the definition
//! granting them.

use crate::TOOLCHAIN_CACHES;
use std::collections::BTreeMap;

/// Windows' machine-wide locations and settings, which the runner gives every
/// extractor on Windows as it gives `SystemRoot`, and the empty stand-ins for the
/// user's data folders (`APPDATA`, `LOCALAPPDATA`) it gives one unless the
/// definition grants the real ones. A tool's base environment passes on those the
/// extractor received.
pub const WINDOWS_BASE: [&str; 18] = [
    "SystemDrive",
    "windir",
    "ProgramFiles",
    "ProgramFiles(x86)",
    "ProgramW6432",
    "CommonProgramFiles",
    "CommonProgramFiles(x86)",
    "CommonProgramW6432",
    "ProgramData",
    "ALLUSERSPROFILE",
    "PROCESSOR_ARCHITECTURE",
    "PROCESSOR_ARCHITEW6432",
    "PATHEXT",
    "ComSpec",
    "NUMBER_OF_PROCESSORS",
    "OS",
    "APPDATA",
    "LOCALAPPDATA",
];

/// The variables a tool's base environment copies from the extractor's environment when it has them: the search
/// path, the Windows directory, the temporary directory the runner gives the extractor, the toolchain caches the
/// runner gives every extractor (Projections' own, kept to a budget: Go's build cache, `GOCACHE`, and module cache,
/// `GOMODCACHE`, Cargo's target directory, `CARGO_TARGET_DIR`, and the list of those the runner set,
/// [`TOOLCHAIN_CACHES`]), and on Windows [`WINDOWS_BASE`].
pub(crate) fn base<'a>() -> impl Iterator<Item = &'a str> {
    [
        "PATH",
        "SystemRoot",
        "TMPDIR",
        "TMP",
        "TEMP",
        "GOCACHE",
        "GOMODCACHE",
        "CARGO_TARGET_DIR",
        TOOLCHAIN_CACHES,
    ]
    .into_iter()
    .chain(WINDOWS_BASE)
    // Set only offline, by the runner, so tools run offline too.
    .chain(crate::OFFLINE_VARIABLES.iter().map(|(name, _)| *name))
}

/// The variable named `name` in `environment`, under the name it was received by, in any case when `ignore_case`, as
/// Windows reads names: the runner passes a granted variable under the spelling the definition grants, such as
/// `AppData`, which a tool's base environment still finds as `APPDATA`.
pub(crate) fn received<'a>(environment: &'a BTreeMap<String, String>, name: &str, ignore_case: bool) -> Option<(&'a String, &'a String)> {
    environment.get_key_value(name).or_else(|| {
        ignore_case
            .then(|| environment.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)))
            .flatten()
    })
}

#[cfg(test)]
mod tests {
    use super::received;
    use std::collections::BTreeMap;

    #[test]
    fn windows_finds_a_variable_in_any_case() {
        let environment = BTreeMap::from([("AppData".to_owned(), r"D:\Profiles\dev\AppData".to_owned())]);
        let found = received(&environment, "APPDATA", true).unwrap();
        assert_eq!(found, (&"AppData".to_owned(), &r"D:\Profiles\dev\AppData".to_owned()));
        assert_eq!(received(&environment, "APPDATA", false), None);
    }
}
