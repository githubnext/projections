//! Interim, until the Swift built-ins' package publishes from its mirror repository
//! (`docs/builtins/README.md#interim-bundling`): the bridge from a Rust built-in to its
//! Swift extractor, deleted when they move out of the CLI.
//!
//! A Swift built-in is a program, an executable product of its library's package (`packages/extractors/swift-api`'s
//! `swift-public-api`), composing the library's defaults as a team's own extractor composes them. SwiftPM builds a
//! package from its source, so the CLI embeds the package's source beside the Swift extractor SDK's
//! (`helpers/swift-extractors`, `helpers/swift-sdk`), and [`run`] builds its program with the machine's Swift (the
//! first `swift` on `PATH` outside the examined repository, never one the repository controls), in release mode, into
//! a build directory of its own kept across runs, then runs it with the request on stdin. The package depends on the
//! SDK by the path `PROJECTIONS_SWIFT_SDK` names, as a custom extractor's starter does
//! (`docs/contracts/extractors.md`). The build runs in an environment of the
//! extractor's base variables and the machine's `SDKROOT` alone, without the definition's grants; the program gets
//! those, as any extractor does.
//! Its extraction is read again here with `serde_json`, its exact numbers as the numbers they are
//! (`numbers::read_written`), so its numbers are what a Rust built-in writes.

use anyhow::{Context as _, Result};
use projections_extractor_sdk::{Context, Diagnostic, Failed, Failure, Scratch, exported, fail, numbers, redaction, take_warnings};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

mod builds;
mod crash;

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
    let excluded: Vec<&Path> = repositories.iter().map(PathBuf::as_path).collect();
    let (swift, version) = machine_swift(cx, program.id, &package, &mut build, &excluded)?;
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
        .envs(program_environment(
            cx.environment(&cx.granted()?),
            &swift,
            &excluded,
            cfg!(windows),
            cx.trusted(),
        )?)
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

/// The variable whose presence stops Windows' lookup of a bare name searching the working directory first.
const NO_CURRENT_DIRECTORY: &str = "NoDefaultCurrentDirectoryInExePath";

/// The file the machine's `swift` runs as from the search path `path`, outside `excluded` (the examined repository):
/// on `windows` `swift.exe` alone, the file that then starts, so the one checked is the one run; or why there is none.
fn find_swift(path: &std::ffi::OsStr, excluded: &[&Path], windows: bool) -> std::result::Result<PathBuf, Unusable> {
    use projections_extractor_sdk::programs::search;
    let name = if windows { format!("{SWIFT}.exe") } else { SWIFT.to_owned() };
    if let Some(swift) = search(&name, path, windows, Some(excluded)) {
        return Ok(swift);
    }
    // One the repository holds is never run, so it is named rather than called missing.
    match search(&name, path, windows, None) {
        Some(inside) => Err(Unusable::OnlyInRepository(inside)),
        None => Err(Unusable::NotOnPath),
    }
}

/// `environment` with the only search path a launch of `swift` (the version probe, the build, the program) runs with:
/// `swift`'s own directory first, then the absolute directories of `environment`'s `PATH` outside `excluded`
/// (`kept_directories`). Nothing the repository holds is found by name, and on Windows no DLL there loads through
/// `PATH`; [`NO_CURRENT_DIRECTORY`] keeps Windows' lookup out of the working directory too.
fn confined(
    mut environment: BTreeMap<String, String>,
    swift: &Path,
    excluded: &[&Path],
    windows: bool,
) -> Result<BTreeMap<String, String>> {
    use projections_extractor_sdk::programs::{kept_directories, path_of};
    let path = path_of(&environment, windows).unwrap_or_default();
    let mut directories: Vec<PathBuf> = swift.parent().map(Path::to_path_buf).into_iter().collect();
    for directory in kept_directories(&path, excluded, windows) {
        if !directories.contains(&directory) {
            directories.push(directory);
        }
    }
    let joined = std::env::join_paths(&directories)
        .context("A directory on PATH can't be put on a search path")?
        .into_string()
        .map_err(|_| anyhow::anyhow!("A directory on PATH isn't UTF-8"))?;
    environment.retain(|name, _| !name.eq_ignore_ascii_case("PATH") && !name.eq_ignore_ascii_case(NO_CURRENT_DIRECTORY));
    environment.insert("PATH".to_owned(), joined);
    environment.insert(NO_CURRENT_DIRECTORY.to_owned(), "1".to_owned());
    Ok(environment)
}

/// The variable the program's package commands (`swift package dump-symbol-graph`, which run the project's code behind
/// `--trust`) find their `swift` with, in place of the program's own confined `PATH`: the extractor's `PATH`'s absolute
/// directories, in order.
pub const TOOL_PATH_VARIABLE: &str = "PROJECTIONS_SWIFT_TOOL_PATH";

/// What the program runs with: `granted` (the extractor's environment, with the definition's grants) [`confined`], so
/// nothing it runs by name is the repository's; and, when the run is `trusted`, the absolute directories of the
/// extractor's `PATH` in [`TOOL_PATH_VARIABLE`] (no relative or empty entry, which would search the working directory),
/// so the package's commands find the toolchain the repository selects, as they did in Rust.
fn program_environment(
    granted: BTreeMap<String, String>,
    swift: &Path,
    excluded: &[&Path],
    windows: bool,
    trusted: bool,
) -> Result<BTreeMap<String, String>> {
    let original = projections_extractor_sdk::programs::path_of(&granted, windows);
    let mut environment = confined(granted, swift, excluded, windows)?;
    // Only the bridge sets it, never a granted variable of the same name.
    environment.retain(|name, _| name != TOOL_PATH_VARIABLE && !(windows && name.eq_ignore_ascii_case(TOOL_PATH_VARIABLE)));
    if let Some(path) = original.filter(|_| trusted) {
        let absolute: Vec<PathBuf> = std::env::split_paths(&path).filter(|directory| directory.is_absolute()).collect();
        let joined = std::env::join_paths(absolute)
            .context("A directory on PATH can't be put on a search path")?
            .into_string()
            .map_err(|_| anyhow::anyhow!("A directory on PATH isn't UTF-8"))?;
        environment.insert(TOOL_PATH_VARIABLE.to_owned(), joined);
    }
    Ok(environment)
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

/// The machine's Swift, at least [`MINIMUM_SWIFT`]: the first `swift` on `PATH` outside the examined repository
/// (`excluded`), which says its version in `environment`, run in the package's directory, and what it said.
/// `environment` is then [`confined`] to it, for the build: what it runs by name is never the repository's either.
fn machine_swift(
    cx: &Context,
    id: &str,
    package: &Path,
    environment: &mut BTreeMap<String, String>,
    excluded: &[&Path],
) -> Result<(PathBuf, String)> {
    let windows = cfg!(windows);
    let path = projections_extractor_sdk::programs::path_of(environment, windows).unwrap_or_default();
    let swift = find_swift(&path, excluded, windows).map_err(|unusable| unusable.failure(id))?;
    *environment = confined(std::mem::take(environment), &swift, excluded, windows)?;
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
/// first one, whose whole text is in the run's log. A tool Swift's backtracer reports crashing says what crashed and
/// where (`crash::crash_report`) rather than the end of its output, which holds only its registers and images.
fn program_failure(id: &str, stage: &str, error: anyhow::Error) -> anyhow::Error {
    if error.downcast_ref::<Failed>().is_some() || error.chain().any(|cause| cause.is::<Failed>()) {
        return error;
    }
    let summary = if stage == "build" {
        format!("The {id} program didn't build with this Swift: the run's log says why")
    } else {
        format!("The {id} program failed: the run's log says why")
    };
    fail(summary, Some(Diagnostic::new(said(&error))))
}

/// `error`'s whole text, with a crashed tool's report in place of the end of its output.
fn said(error: &anyhow::Error) -> String {
    let text = format!("{error:#}");
    let Some(failure) = error.chain().find_map(|cause| cause.downcast_ref::<Failure>()) else {
        return text;
    };
    let stderr = String::from_utf8_lossy(&failure.stderr);
    let Some(report) = crash::crash_report(&redaction::without_credentials(&stderr)) else {
        return text;
    };
    let end = failure.said();
    if text.contains(&end) {
        text.replacen(&end, &report, 1)
    } else {
        format!("{text}\n{report}")
    }
}

#[cfg(test)]
mod tests {
    use super::{NO_CURRENT_DIRECTORY, Unusable, confined, find_swift, machine_sdk, said, version};
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    /// A build whose Swift crashed says what crashed and where, not the registers and images its output ends with.
    #[test]
    fn a_crashed_build_says_the_crash_not_the_end_of_its_output() {
        let mut stderr = String::from(
            "*** Program crashed: Bad pointer dereference at 0x0 ***\nThread 7 crashed:\n0 0x01 Workspace.load() in swift-package\n",
        );
        stderr.push_str(&"Registers:\nrax 0x0000000000000007\n".repeat(200));
        let failure = projections_extractor_sdk::Failure {
            message: "/usr/bin/swift was stopped by SIGSEGV".to_owned(),
            stdout: Vec::new(),
            stderr: stderr.into_bytes(),
            words: Vec::new(),
        };
        let error = anyhow::Error::new(failure).context("Building the built-in's Swift program failed");
        let text = said(&error);
        assert!(
            text.starts_with("Building the built-in's Swift program failed: /usr/bin/swift was stopped by SIGSEGV: "),
            "{text}"
        );
        assert!(
            text.contains("Program crashed: Bad pointer dereference") && text.contains("Workspace.load()"),
            "{text}"
        );
        assert!(!text.contains("rax"), "{text}");
    }

    /// A file at `path`, executable on Unix, as a program on PATH is.
    fn program(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    #[test]
    fn every_launch_searches_only_swifts_directory_and_path_outside_the_repository() {
        let machine = tempfile::tempdir().unwrap();
        let repository = tempfile::tempdir().unwrap();
        let toolchain = machine.path().join("toolchain/bin");
        let other = machine.path().join("bin");
        let inside = repository.path().join("bin");
        program(&toolchain.join("swift"));
        std::fs::create_dir_all(&other).unwrap();
        // A DLL-named file in the repository, on PATH ahead of the toolchain's directory.
        program(&inside.join("swiftCore.dll"));
        let excluded = [repository.path()];
        let path = std::env::join_paths([inside.as_path(), Path::new("relative"), other.as_path(), toolchain.as_path()]).unwrap();
        let environment = BTreeMap::from([
            ("Path".to_owned(), path.to_string_lossy().into_owned()),
            ("KEPT".to_owned(), "1".to_owned()),
        ]);
        let confined = confined(environment, &toolchain.join("swift"), &excluded, true).unwrap();
        let expected = std::env::join_paths([toolchain.as_path(), other.as_path()]).unwrap();
        assert_eq!(
            confined,
            BTreeMap::from([
                ("KEPT".to_owned(), "1".to_owned()),
                (NO_CURRENT_DIRECTORY.to_owned(), "1".to_owned()),
                ("PATH".to_owned(), expected.to_string_lossy().into_owned()),
            ])
        );
    }

    #[test]
    fn only_a_trusted_run_gives_the_packages_commands_the_path_as_it_was() {
        use super::{TOOL_PATH_VARIABLE, program_environment};
        let machine = tempfile::tempdir().unwrap();
        let repository = tempfile::tempdir().unwrap();
        let toolchain = machine.path().join("bin");
        let inside = repository.path().join("bin");
        program(&toolchain.join("swift"));
        program(&inside.join("project-swift"));
        let path = std::env::join_paths([inside.as_path(), toolchain.as_path()])
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let granted = BTreeMap::from([
            ("PATH".to_owned(), path.clone()),
            (TOOL_PATH_VARIABLE.to_owned(), "granted".to_owned()),
        ]);
        let excluded = [repository.path()];
        let swift = toolchain.join("swift");
        let untrusted = program_environment(granted.clone(), &swift, &excluded, false, false).unwrap();
        assert_eq!(untrusted.get(TOOL_PATH_VARIABLE), None);
        // Windows reads names in any case, so a differently-cased granted one goes too.
        let cased = BTreeMap::from([
            ("PATH".to_owned(), path.clone()),
            (TOOL_PATH_VARIABLE.to_lowercase(), "granted".to_owned()),
        ]);
        let on_windows = program_environment(cased, &swift, &excluded, true, false).unwrap();
        assert!(!on_windows.keys().any(|name| name.eq_ignore_ascii_case(TOOL_PATH_VARIABLE)));
        let trusted = program_environment(granted, &swift, &excluded, false, true).unwrap();
        assert_eq!(trusted.get(TOOL_PATH_VARIABLE), Some(&path));
        // The program's own PATH stays confined either way.
        assert_eq!(trusted.get("PATH"), untrusted.get("PATH"));
        assert_eq!(trusted.get("PATH").map(String::as_str), Some(toolchain.to_string_lossy().as_ref()));
    }

    #[test]
    fn the_packages_commands_path_holds_no_relative_or_empty_entry() {
        use super::{TOOL_PATH_VARIABLE, program_environment};
        let machine = tempfile::tempdir().unwrap();
        let toolchain = machine.path().join("bin");
        program(&toolchain.join("swift"));
        let other = machine.path().join("other");
        let separator = if cfg!(windows) { ";" } else { ":" };
        let path = ["relative/bin", &toolchain.to_string_lossy(), "", ".", &other.to_string_lossy(), ""].join(separator);
        let granted = BTreeMap::from([("PATH".to_owned(), path)]);
        let repository = tempfile::tempdir().unwrap();
        let trusted = program_environment(granted, &toolchain.join("swift"), &[repository.path()], false, true).unwrap();
        let expected = std::env::join_paths([toolchain.as_path(), other.as_path()]).unwrap();
        assert_eq!(trusted.get(TOOL_PATH_VARIABLE).map(String::as_str), expected.to_str());
    }

    #[test]
    fn on_windows_the_swift_checked_is_the_swift_exe_that_runs() {
        let machine = tempfile::tempdir().unwrap();
        let repository = tempfile::tempdir().unwrap();
        let outside = machine.path().join("bin");
        let inside = repository.path().join("bin");
        // An extensionless `swift` outside the repository, and the `swift.exe` Rust would start inside it.
        program(&outside.join("swift"));
        program(&inside.join("swift.exe"));
        let excluded = [repository.path()];
        let path = std::env::join_paths([outside.as_path(), inside.as_path()]).unwrap();
        assert!(matches!(find_swift(&path, &excluded, true), Err(Unusable::OnlyInRepository(_))));
        program(&outside.join("swift.exe"));
        assert_eq!(find_swift(&path, &excluded, true).ok(), Some(outside.join("swift.exe")));
        assert_eq!(find_swift(&path, &excluded, false).ok(), Some(outside.join("swift")));
    }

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
