//! Interim, until the Swift built-ins' package publishes from its mirror repository
//! (`.decisions/0102-built-ins-bundled-until-their-package-publishes.md`): the bridge from a Rust built-in to its
//! Swift extractor, deleted when they move out of the CLI.
//!
//! A Swift built-in is a program, an executable product of its library's package (`packages/extractors/swift-api`'s
//! `swift-public-api`), composing the library's defaults as a team's own extractor composes them. SwiftPM builds a
//! package from its source, so the CLI embeds the package's source beside the Swift extractor SDK's
//! (`helpers/swift-extractors`, `helpers/swift-sdk`), and [`run`] builds its program with the machine's Swift (the
//! first `swift` on `PATH` outside the examined repository, never one the repository controls), in release mode, into
//! a build directory of its own kept across runs, then runs it with the request on stdin. The package depends on the
//! SDK by the path `PROJECTIONS_SWIFT_SDK` names, as a custom extractor's starter does
//! (`.decisions/0091-sdks-bundled-until-their-registry-publishes.md`). The build runs in an environment of the
//! extractor's base variables and the machine's `SDKROOT` alone, without the definition's grants; the program gets
//! those, as any extractor does.
//! Its extraction is read again here with `serde_json`, its exact numbers as the numbers they are
//! (`numbers::read_written`), so its numbers are what a Rust built-in writes.

use anyhow::{Context as _, Result};
use projections_extractor_sdk::{Context, Diagnostic, Failed, Scratch, exported, fail, numbers, take_warnings};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

mod builds;

pub use builds::{BUILDS, Pruned, prune};

/// Where an installed distribution keeps the Swift extractor SDK's package, relative to its helper directory.
pub const SDK_ASSET: &str = "helpers/swift-sdk/projections-swift";

/// Where an installed distribution keeps the Swift built-ins' package, relative to its helper directory.
pub const EXTRACTORS_ASSET: &str = "helpers/swift-extractors/swift-api";

/// The variable the built-ins' manifest reads the SDK's directory from.
pub const SDK_VARIABLE: &str = "PROJECTIONS_SWIFT_SDK";

/// The machine's Swift SDK, which Swift's Windows installer sets and its compiler needs to find its standard library.
pub const SDK_ROOT: &str = "SDKROOT";

/// The program that builds and runs a built-in's program, found on `PATH`.
pub const SWIFT: &str = "swift";

/// The oldest Swift the SDK and the built-ins' package build with (`packages/extractors/sdk-swift/README.md#why-it-is-built-this-way`).
pub const MINIMUM_SWIFT: (u64, u64) = (6, 4);

/// The file the program reads the revision's files from (`repository.files.file`), in the run's own directory.
const LISTING: &str = "files.json";

/// The build directory in a source checkout, below its `target`.
const SOURCE_BUILDS: &str = "swift-built-ins";

/// A Swift built-in: what [`run`] runs, and what its extraction must be.
pub struct Program {
    /// The built-in's ID, which names its program, an executable product of the package.
    pub id: &'static str,
    /// The schema of its extraction.
    pub schema: &'static str,
    /// Checks the extraction beyond its envelope.
    pub validate: fn(&Value) -> Result<()>,
}

/// The extraction `program` writes for the revision `cx` examines: its program, built with the machine's Swift, run
/// with the request on stdin, its warnings reported to `cx` and its failure report read as its failure.
pub fn run(cx: &Context, program: &Program) -> Result<Value> {
    let (sdk, package) = located(cx, program)?;
    let scratch = Scratch::temporary("swift")?;
    let mut build = cx.environment(&[]);
    build.insert(SDK_VARIABLE.into(), sdk.to_string_lossy().into_owned());
    let repositories = projections_extractor_python_support::repositories(cx);
    if let Some(root) = machine_sdk(std::env::var_os(SDK_ROOT), &repositories) {
        build.insert(SDK_ROOT.into(), root.to_string_lossy().into_owned());
    }
    let (swift, version) = machine_swift(cx, program.id, &package, &build)?;
    let (builds, _in_use) = builds(cx, &version, &scratch.0)?;
    let swift_build = |extra: &[&str], purpose: &str| {
        cx.tool(swift.to_string_lossy())
            .args(["build", "-c", "release", "--product", program.id, "--package-path"])
            .arg(package.to_string_lossy())
            .arg("--scratch-path")
            .arg(builds.to_string_lossy())
            .args(extra.iter().copied())
            .dir(&package)
            .env_clear()
            .envs(build.clone())
            .skip_trust_check()
            .purpose(purpose)
            .run_reporting()
    };
    swift_build(&[], "Building the built-in's Swift program").map_err(|error| program_failure(program.id, "build", error))?;
    let shown = swift_build(&["--show-bin-path"], "Finding the built-in's Swift program")
        .map_err(|error| program_failure(program.id, "build", error))?;
    let executable = Path::new(shown.stdout.trim()).join(format!("{}{}", program.id, std::env::consts::EXE_SUFFIX));
    let listing = scratch.0.join(LISTING);
    std::fs::write(&listing, serde_json::to_vec(cx.repository_files()?)?)?;
    let mut request = cx.request().clone();
    request["repository"]["files"]["file"] = json!(listing.to_string_lossy());
    // The program writes its extraction to stdout, which this reads: the request's result file is this process's own.
    if let Some(fields) = request.as_object_mut() {
        fields.remove("result");
    }
    // In the run's private scratch directory, never the repository: Windows looks for a program's DLLs, the Swift
    // runtime's among them, in its current directory before PATH, so one the repository holds would run. The program
    // finds the project from the request, as the SDK reads it.
    let output = cx
        .tool(executable.to_string_lossy())
        .dir(&scratch.0)
        .stdin(serde_json::to_string(&request)?)
        .env_clear()
        .envs(cx.environment(&cx.granted()?))
        .skip_trust_check()
        .run_reporting()
        .map_err(|error| program_failure(program.id, "program", error))?;
    let mut value: Value =
        serde_json::from_str(&output.stdout).with_context(|| format!("The {} program did not write an extraction", program.id))?;
    if let Some(object) = value.as_object_mut() {
        for warning in take_warnings(object) {
            cx.warn(warning);
        }
    }
    numbers::read_written(&mut value);
    let value = exported(value, program.schema)?;
    (program.validate)(&value)?;
    Ok(value)
}

/// The SDK's package and the built-ins' package: an installed distribution keeps them in its helper directory, and a
/// source checkout in `packages/extractors`.
fn located(cx: &Context, program: &Program) -> Result<(PathBuf, PathBuf)> {
    let extractors = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let sdk = cx.helper(SDK_ASSET, extractors.join("sdk-swift"))?;
    let package = cx.helper(EXTRACTORS_ASSET, extractors.join("swift-api"))?;
    let Some(missing) = [&sdk, &package]
        .into_iter()
        .map(|directory| directory.join("Package.swift"))
        .find(|manifest| !manifest.is_file())
    else {
        return Ok((sdk, package));
    };
    Err(fail(
        "This Projections distribution lacks the Swift built-ins' programs: install Projections again",
        Some(Diagnostic::new(format!(
            "`{}` builds its Swift program with the Swift extractor SDK, which this distribution lacks ({} is missing)",
            program.id,
            missing.display()
        ))),
    ))
}

/// Why the machine's Swift can't build a built-in's program.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Unusable {
    /// No `swift` is on `PATH`.
    NotOnPath,
    /// The only `swift` on `PATH` is inside the examined repository, which controls what it runs.
    OnlyInRepository(PathBuf),
    /// The `swift` on `PATH` didn't run.
    DidntRun(PathBuf),
    /// The `swift` on `PATH` didn't say its version.
    NoVersion(PathBuf),
    /// The `swift` on `PATH` is older than [`MINIMUM_SWIFT`].
    TooOld(PathBuf, (u64, u64)),
}

impl Unusable {
    /// The failure's summary for the built-in `id`: what to do, naming the real cause and the version it needs.
    fn summary(&self, id: &str) -> String {
        let (major, minor) = MINIMUM_SWIFT;
        let needs = format!("{id} needs Swift {major}.{minor} or newer on PATH, which builds its program");
        match self {
            Self::NotOnPath => format!("{needs}: install Swift ({INSTALL})"),
            Self::OnlyInRepository(_) => {
                format!(
                    "{needs}, outside the repository: the only swift on PATH is the repository's, which it never runs; install Swift ({INSTALL})"
                )
            }
            Self::DidntRun(_) => format!("{needs}, and the swift on PATH didn't run: check that it works, or install Swift ({INSTALL})"),
            Self::NoVersion(_) => {
                format!("{needs}, and the swift on PATH didn't say its version: check that it works, or install Swift ({INSTALL})")
            }
            Self::TooOld(_, (found_major, found_minor)) => {
                format!("{needs}, and the swift on PATH is Swift {found_major}.{found_minor}: install a newer Swift ({INSTALL})")
            }
        }
    }

    /// The failure's first error: which `swift` it found, and what it said or did.
    fn detail(&self, id: &str) -> String {
        let (major, minor) = MINIMUM_SWIFT;
        let reason = match self {
            Self::NotOnPath => format!("{SWIFT} isn't on PATH"),
            Self::OnlyInRepository(swift) => {
                format!(
                    "{SWIFT} is on PATH only inside the repository ({}), which controls what it runs",
                    swift.display()
                )
            }
            Self::DidntRun(swift) => format!("{} didn't run", swift.display()),
            Self::NoVersion(swift) => format!("{} didn't say its version", swift.display()),
            Self::TooOld(swift, (found_major, found_minor)) => format!("{} is Swift {found_major}.{found_minor}", swift.display()),
        };
        format!("`{id}` builds and runs its program with the machine's Swift {major}.{minor} or newer, outside the repository: {reason}")
    }

    fn failure(&self, id: &str) -> anyhow::Error {
        fail(self.summary(id), Some(Diagnostic::new(self.detail(id))))
    }
}

/// Where to install Swift.
const INSTALL: &str = "https://www.swift.org/install/";

/// The machine's Swift, at least [`MINIMUM_SWIFT`]: the first `swift` on `PATH` outside the examined repository, which
/// says its version in `environment`, run in the package's directory, and what it said.
fn machine_swift(cx: &Context, id: &str, package: &Path, environment: &BTreeMap<String, String>) -> Result<(PathBuf, String)> {
    let path = environment
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("PATH"))
        .map(|(_, value)| value.as_str());
    let repositories = projections_extractor_python_support::repositories(cx);
    let swift = match projections_extractor_python_support::resolve(SWIFT, path, &repositories) {
        Ok(swift) => swift,
        // One the repository holds is never run, so it is named rather than called missing.
        Err(_) => {
            let unusable = match projections_extractor_python_support::resolve(SWIFT, path, &[]) {
                Ok(inside) => Unusable::OnlyInRepository(inside),
                Err(_) => Unusable::NotOnPath,
            };
            return Err(unusable.failure(id));
        }
    };
    let said = cx
        .tool(swift.to_string_lossy())
        .arg("--version")
        .dir(package)
        .env_clear()
        .envs(environment.clone())
        .skip_trust_check()
        .run_reporting()
        .map_err(|_| Unusable::DidntRun(swift.clone()).failure(id))?;
    let said = format!("{}\n{}", said.stdout, said.stderr);
    match version(&said) {
        Some(found) if found >= MINIMUM_SWIFT => Ok((swift, said.trim().to_owned())),
        Some(found) => Err(Unusable::TooOld(swift, found).failure(id)),
        None => Err(Unusable::NoVersion(swift).failure(id)),
    }
}

/// The machine's Swift SDK, `value` (`SDKROOT` as this process has it), for the program's build: an absolute directory
/// outside the examined `repositories`, as the machine's Swift is, so the repository never chooses what builds it.
fn machine_sdk(value: Option<std::ffi::OsString>, repositories: &[PathBuf]) -> Option<PathBuf> {
    let root = PathBuf::from(value?);
    let canonical = root.canonicalize().ok().filter(|_| root.is_absolute())?;
    // The directory checked, not a link to it, which could be pointed elsewhere after the check.
    (canonical.is_dir() && !repositories.iter().any(|repository| canonical.starts_with(repository))).then_some(canonical)
}

/// The major and minor version `swift --version` says: `6.4` in `Apple Swift version 6.4.1 (…)` or
/// `Swift version 6.4 (swift-6.4-RELEASE)`.
fn version(said: &str) -> Option<(u64, u64)> {
    let (_, rest) = said.split_once("Swift version ")?;
    let mut parts = rest.split(|character: char| !character.is_ascii_digit());
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

/// The build directory of the programs for the toolchain that said `version`, kept across runs: beside the helper
/// directory in the per-user cache, named for the helpers and the toolchain, or, in a source checkout, below its
/// `target`; with a helper directory of its own (`PROJECTIONS_COLLECTOR_ASSETS`), in this run's `scratch`. The lock a
/// kept one comes with keeps `projections cache prune` from removing it until the run ends.
fn builds(cx: &Context, version: &str, scratch: &Path) -> Result<(PathBuf, Option<builds::InUse>)> {
    let mut hasher = DefaultHasher::new();
    version.hash(&mut hasher);
    let toolchain = format!("{:0width$x}", hasher.finish(), width = builds::TOOLCHAIN_DIGITS);
    let directory = match cx.helper_directory()? {
        Some(helpers) => match builds::unpacked(&helpers) {
            Some((base, identity)) => base.join(BUILDS).join(format!("{identity}-{toolchain}")),
            // A helper directory `PROJECTIONS_COLLECTOR_ASSETS` names is in no per-user cache: the program is built for
            // this run alone, in its scratch directory.
            None => {
                let directory = scratch.join("build");
                builds::private_directory(&directory)?;
                return Ok((directory, None));
            }
        },
        None => Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("..")
            .join("target")
            .join(SOURCE_BUILDS)
            .join(toolchain),
    };
    let in_use = builds::in_use(directory.parent().context("A build directory has a parent")?)?;
    builds::private_directory(&directory)?;
    Ok((directory, Some(in_use)))
}

/// Why `id`'s program failed to `stage` (build or run): the failure it reported, else that it failed, its error the
/// first one, whose whole text is in the run's log.
fn program_failure(id: &str, stage: &str, error: anyhow::Error) -> anyhow::Error {
    if error.downcast_ref::<Failed>().is_some() || error.chain().any(|cause| cause.is::<Failed>()) {
        return error;
    }
    let summary = if stage == "build" {
        format!("The {id} program didn't build with this Swift: the run's log says why")
    } else {
        format!("The {id} program failed: the run's log says why")
    };
    fail(summary, Some(Diagnostic::new(format!("{error:#}"))))
}

#[cfg(test)]
mod tests {
    use super::{Unusable, machine_sdk, version};
    use std::path::PathBuf;

    #[test]
    fn a_swift_that_cant_build_the_program_is_said_as_it_is() {
        let swift = PathBuf::from("/opt/swift/bin/swift");
        let summary = |unusable: Unusable| unusable.summary("swift-public-api");
        for unusable in [
            Unusable::NotOnPath,
            Unusable::OnlyInRepository(swift.clone()),
            Unusable::DidntRun(swift.clone()),
            Unusable::NoVersion(swift.clone()),
            Unusable::TooOld(swift.clone(), (5, 10)),
        ] {
            assert!(
                summary(unusable.clone()).starts_with("swift-public-api needs Swift 6.4 or newer on PATH"),
                "{unusable:?}"
            );
        }
        assert!(summary(Unusable::NotOnPath).ends_with(": install Swift (https://www.swift.org/install/)"));
        assert!(summary(Unusable::OnlyInRepository(swift.clone())).contains("the only swift on PATH is the repository's"));
        assert!(summary(Unusable::DidntRun(swift.clone())).contains("the swift on PATH didn't run"));
        assert!(summary(Unusable::NoVersion(swift.clone())).contains("didn't say its version"));
        assert!(summary(Unusable::TooOld(swift.clone(), (5, 10))).contains("the swift on PATH is Swift 5.10: install a newer Swift"));
        assert!(
            Unusable::OnlyInRepository(swift)
                .detail("swift-public-api")
                .contains("only inside the repository (/opt/swift/bin/swift)")
        );
    }

    #[test]
    fn the_build_gets_the_machines_sdk_never_one_in_the_repository() {
        let machine = tempfile::tempdir().unwrap();
        let repository = tempfile::tempdir().unwrap();
        let repositories = [repository.path().canonicalize().unwrap()];
        let inside = repository.path().join("sdk");
        std::fs::create_dir(&inside).unwrap();
        let canonical = machine.path().canonicalize().unwrap();
        assert_eq!(machine_sdk(Some(machine.path().into()), &repositories), Some(canonical.clone()));
        assert_eq!(machine_sdk(Some(inside.clone().into()), &repositories), None);
        #[cfg(unix)]
        {
            // A link in the repository to the machine's SDK is the SDK's own directory, never the link.
            let link = repository.path().join("link");
            std::os::unix::fs::symlink(machine.path(), &link).unwrap();
            assert_eq!(machine_sdk(Some(link.into()), &repositories), Some(canonical));
        }
        assert_eq!(machine_sdk(Some("relative".into()), &repositories), None);
        assert_eq!(machine_sdk(Some(machine.path().join("missing").into()), &repositories), None);
        assert_eq!(machine_sdk(None, &repositories), None);
    }

    #[test]
    fn reads_the_version_swift_says() {
        assert_eq!(
            version("swift-driver version: 1.168.6 Apple Swift version 6.4.4 (swiftlang-6.4.4.3.6 clang-2100.5.3.3)"),
            Some((6, 4))
        );
        assert_eq!(
            version("Swift version 6.4 (swift-6.4-RELEASE)\nTarget: x86_64-unknown-linux-gnu"),
            Some((6, 4))
        );
        assert_eq!(version("Swift version 5.10.1 (swift-5.10.1-RELEASE)"), Some((5, 10)));
        assert_eq!(version("swift: command not found"), None);
    }
}
