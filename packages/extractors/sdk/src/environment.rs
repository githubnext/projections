//! The variables every tool an extractor runs receives from the extractor's own environment, without the definition
//! granting them.

use crate::TOOLCHAIN_CACHES;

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
}
