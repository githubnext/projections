//! Interim, until the Swift extractor SDK's mirror repository publishes it
//! (`.decisions/0087-sdks-bundled-until-their-registry-publishes.md`): the Swift extractor SDK's package
//! (`packages/extractors/sdk-swift`), which lets a Swift extractor read its request and write its extraction without
//! handling the protocol's JSON. SwiftPM finds a dependency only through the manifest that declares it, so the runner
//! gives the package to a custom extractor run with `swift run` through the manifest's own environment: it sets
//! [`VARIABLE`] to the package's directory, named `projections-swift` as the mirror's URL names it, and the starter's
//! `Package.swift` depends on that path when it is set, else on the mirror by URL. A distribution embeds the package's
//! manifest, sources and tests (`helpers/swift-sdk`) and unpacks them with its other helpers on first use; a source
//! build copies its checkout's into the per-user cache. A team's repository then holds only its own source.
//!
//! SwiftPM builds into the package's own `.build` by default, which would be inside the examined repository, so the
//! runner also names a build directory of its own ([`scratch_path`]): the projection's extractor cache, kept warm across
//! extractions, unless the command names one itself.

use std::{
    borrow::Cow,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result};

/// The variable the starter's manifest reads the package's directory from.
pub const VARIABLE: &str = "PROJECTIONS_SWIFT_SDK";

/// The package's directory name, which is its identity to SwiftPM: the mirror's, `githubnext/projections-swift`.
pub const PACKAGE: &str = "projections-swift";

/// Where a distribution keeps the package, relative to its helper directory.
const INSTALLED: &str = "helpers/swift-sdk/projections-swift";

/// The package in a source checkout, from this crate.
const SOURCE: &str = "../extractors/sdk-swift";

/// What of the package a source build copies: the manifest and the targets it declares.
const SOURCE_PARTS: [&str; 3] = ["Package.swift", "Sources", "Tests"];

/// Where the package is mounted in a container.
pub const CONTAINER_DIRECTORY: &str = "/projections/swift/projections-swift";

/// The build directory in a container, whose only writable place is `/tmp`.
pub const CONTAINER_SCRATCH: &str = "/tmp/swiftpm";

/// The build directory's name in the projection's extractor cache.
pub const SCRATCH: &str = "swiftpm";

/// Why a Swift extractor can't find the SDK with this CLI, and what to do about it.
pub const MISSING: &str = "This Projections CLI has no copy of the Swift extractor SDK, which the runner gives a Swift \
                           extractor run with `swift run`. Install a release of Projections, or build the CLI from its \
                           checkout";

/// The options that name SwiftPM's build directory.
const SCRATCH_OPTIONS: [&str; 2] = ["--scratch-path", "--build-path"];

/// Whether `argv` builds and runs a package with SwiftPM: its program is the bare name `swift`, and its subcommand
/// `run`. A script (`swift extract.swift`) and a path to a toolchain's `swift` run as written.
pub fn runs_package(argv: &[String]) -> bool {
    matches!(argv, [program, subcommand, ..] if program == "swift" && subcommand == "run")
}

/// The package's directory: under the helper directory `PROJECTIONS_COLLECTOR_ASSETS` names, else in the helpers this
/// executable embeds, unpacked and verified under the cache base `base` (default: the per-user cache), else, in a
/// source build, a copy of the checkout's, unpacked the same way. `None` when there is none.
pub fn package_in(base: Option<&Path>) -> Result<Option<PathBuf>> {
    if let Some(directory) = crate::assets::collector_override()? {
        let package = directory.join(INSTALLED);
        return Ok(package.is_dir().then_some(package));
    }
    if let Some(helpers) = crate::assets::collector_directory_in(base)? {
        let package = helpers.join(INSTALLED);
        return Ok(package.is_dir().then_some(package));
    }
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join(SOURCE);
    if !source.join("Package.swift").is_file() {
        return Ok(None);
    }
    let mut files = Vec::new();
    for part in SOURCE_PARTS {
        collect(&source, part, &mut files)?;
    }
    let entries: Vec<(&str, &[u8])> = files.iter().map(|(path, bytes)| (path.as_str(), bytes.as_slice())).collect();
    let base = match base {
        Some(base) => base.to_owned(),
        None => crate::cache::base()?,
    };
    let directory = crate::cache::unpack(&base, concat!(env!("CARGO_PKG_VERSION"), "-swift-source"), &entries)?;
    Ok(Some(directory.join(PACKAGE)))
}

/// Adds `relative` under `source`, a file or every file in a directory, to `files` as `projections-swift/<relative>`.
fn collect(source: &Path, relative: &str, files: &mut Vec<(String, Vec<u8>)>) -> Result<()> {
    let path = source.join(relative);
    let metadata = fs::symlink_metadata(&path).with_context(|| format!("Cannot read {}", path.display()))?;
    if metadata.is_dir() {
        let mut names: Vec<String> = fs::read_dir(&path)?
            .map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
            .collect::<Result<_, _>>()?;
        names.sort();
        for name in names {
            collect(source, &format!("{relative}/{name}"), files)?;
        }
    } else if metadata.is_file() {
        files.push((format!("{PACKAGE}/{relative}"), fs::read(&path)?));
    }
    Ok(())
}

/// `argv` with SwiftPM's build directory named `directory`, right after `run`, unless it names one itself
/// ([`SCRATCH_OPTIONS`], before any `--` that starts the executable's arguments). Any argv that doesn't run a package
/// ([`runs_package`]) as it is.
pub fn scratch_path<'a>(argv: &'a [String], directory: &str) -> Cow<'a, [String]> {
    let named = argv.iter().take_while(|argument| *argument != "--").any(|argument| {
        SCRATCH_OPTIONS
            .iter()
            .any(|option| argument == option || argument.starts_with(&format!("{option}=")))
    });
    if !runs_package(argv) || named {
        return Cow::Borrowed(argv);
    }
    let mut argv = argv.to_vec();
    argv.splice(2..2, ["--scratch-path".to_owned(), directory.to_owned()]);
    Cow::Owned(argv)
}

/// `argv` building in [`SCRATCH`] under `cache` ([`scratch_path`]) when it runs with the SDK's `package`, as it is
/// otherwise: SwiftPM would otherwise build into the examined repository.
pub fn built_in<'a>(argv: &'a [String], package: Option<&Path>, cache: Option<&Path>) -> Cow<'a, [String]> {
    match cache.filter(|_| package.is_some()) {
        Some(cache) => Cow::Owned(scratch_path(argv, &cache.join(SCRATCH).to_string_lossy()).into_owned()),
        None => Cow::Borrowed(argv),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| (*part).to_owned()).collect()
    }

    #[test]
    fn a_package_run_gets_a_build_directory_of_the_runners_unless_it_names_one() {
        assert_eq!(
            scratch_path(&argv(&["swift", "run", "--package-path", "p", "Extract"]), "/cache/swiftpm"),
            argv(&["swift", "run", "--scratch-path", "/cache/swiftpm", "--package-path", "p", "Extract"])
        );
        for written in [
            argv(&["swift", "run", "--scratch-path", "own", "Extract"]),
            argv(&["swift", "run", "--build-path=own"]),
            argv(&["swift", "extract.swift"]),
            argv(&["/opt/swift/bin/swift", "run"]),
            argv(&["python3", "extract.py"]),
            argv(&[]),
        ] {
            assert_eq!(scratch_path(&written, "/cache/swiftpm"), written, "{written:?}");
        }
        assert_eq!(
            scratch_path(&argv(&["swift", "run", "--", "--scratch-path"]), "/s"),
            argv(&["swift", "run", "--scratch-path", "/s", "--", "--scratch-path"]),
            "after --, the executable's arguments"
        );
    }

    #[test]
    fn only_a_bare_swift_run_takes_the_package() {
        assert!(runs_package(&argv(&["swift", "run", "--package-path", "p"])));
        assert!(!runs_package(&argv(&["swift", "extract.swift"])));
        assert!(!runs_package(&argv(&["swift"])));
        assert!(!runs_package(&argv(&["/usr/bin/swift", "run"])));
    }

    #[test]
    fn a_source_build_copies_its_checkouts_package_under_the_mirrors_name() {
        let base = tempfile::tempdir().unwrap();
        let package = package_in(Some(base.path())).unwrap().expect("this checkout's package");
        assert_eq!(package.file_name().unwrap(), PACKAGE);
        assert!(package.join("Package.swift").is_file());
        assert!(package.join("Sources/ProjectionsExtractor/Extractor.swift").is_file());
        assert!(!package.join("Conformance").exists(), "only the package's own targets");
        assert_eq!(package_in(Some(base.path())).unwrap(), Some(package), "verified and reused");
    }
}
