//! Running a Go SDK module program with the machine's Go, for a built-in that runs none of the examined repository's
//! code (`go-orm-schema`): [`run_machine_program`].
//!
//! The `go` that runs is the first on `PATH`, as `python-support` finds the machine's Python. It runs in the Go SDK
//! module's directory, not the repository's, in
//! an environment of its own: the extractor's base environment without its grants or any of the user's Go settings, a
//! workspace, toolchain switching, `GOFLAGS` and the user's `go env -w` file turned off, no proxy, checksum database or
//! cgo, and a private `GOPATH` and temporary directory. The module uses only the Go standard library, so it builds with
//! nothing fetched. The program reads the revision's files as the runner lists them, through the Go SDK, and its `PATH`
//! holds only the machine's `git`, found as its `go` is.

use crate::{HELPER_ASSET, MINIMUM_GO, go_version};
use anyhow::{Context as _, Result, bail};
use projections_extractor_sdk::programs;
use projections_extractor_sdk::{Context, Diagnostic, Failed, Scratch, fail, numbers, take_warnings};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The program that runs a built-in's Go program, found on `PATH`.
pub const GO: &str = "go";

/// The program that reads a commit from Git objects, which the built-in's program runs.
const GIT: &str = "git";

/// The file the program reads the revision's files from (`repository.files.file`), in the run's own directory.
const LISTING: &str = "files.json";

/// The variables the program's Go gets whatever the extractor's environment holds: Go reads no workspace, never
/// switches toolchains, takes no flags or settings from the user's configuration, fetches nothing and builds without C.
const ISOLATION: [(&str, &str); 8] = [
    ("GOWORK", "off"),
    ("GOTOOLCHAIN", "local"),
    ("GOFLAGS", ""),
    ("GOENV", "off"),
    ("GOPROXY", "off"),
    ("GOSUMDB", "off"),
    ("GONOSUMDB", ""),
    ("CGO_ENABLED", "0"),
];

/// The extraction the Go SDK module's program `package` (`./cmd/<id>`) writes for the revision `cx` examines, run with
/// the machine's Go, isolated (see the module's documentation), the request on stdin and the revision's files listed for
/// it: its warnings reported to `cx` and its failure report read as its failure.
pub fn run_machine_program(cx: &Context, package: &str) -> Result<Value> {
    let extractor = cx.extractor();
    let helper = cx.helper(HELPER_ASSET, Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("sdk-go"))?;
    if !helper.join("go.mod").is_file() || !helper.join(package).is_dir() {
        return Err(fail(
            "This installation of Projections lacks the Go SDK module the extractor runs: install Projections again",
            Some(Diagnostic::new(format!(
                "`{extractor}` requires the installed Go SDK module (`go.mod` and `{package}`)"
            ))),
        ));
    }
    let scratch = Scratch::temporary("go")?;
    let mut environment = isolated(cx, &scratch.0);
    let go = machine_go(cx, extractor, &helper, &environment)?;
    // The program runs only `git`, to read a commit from Git objects: its PATH is the directory of the machine's, found
    // as its Go is.
    let git = resolve(GIT, environment.get("PATH").map(String::as_str)).ok();
    environment.insert("PATH".into(), program_path(git.as_deref()));
    let listing = scratch.0.join(LISTING);
    std::fs::write(&listing, serde_json::to_vec(cx.repository_files()?)?)?;
    let mut request = cx.request().clone();
    request["repository"]["files"]["file"] = json!(listing.to_string_lossy());
    // The program writes its extraction to stdout, which this reads: the request's result file is this process's own.
    if let Some(fields) = request.as_object_mut() {
        fields.remove("result");
    }
    let output = cx
        .tool(go.to_string_lossy())
        .args(["run", "-mod=mod", "-buildvcs=false", package])
        .dir(&helper)
        .stdin(serde_json::to_string(&request)?)
        .env_clear()
        .envs(environment)
        .skip_trust_check()
        .run_reporting()
        .map_err(|error| program_failure(extractor, error))?;
    let mut value: Value =
        serde_json::from_str(&output.stdout).with_context(|| format!("The {extractor} program did not write an extraction"))?;
    if let Some(object) = value.as_object_mut() {
        for warning in take_warnings(object) {
            cx.warn(warning);
        }
    }
    // The Go SDK's writer wrote its exact numbers, which this extractor's own writer writes again.
    numbers::read_written(&mut value);
    Ok(value)
}

/// The environment the program's Go runs in: the extractor's base environment (with the build and module caches the
/// runner gives every extractor, `GOCACHE` and `GOMODCACHE`) without any other Go variable, then [`ISOLATION`], a
/// private `GOPATH` and `GOTMPDIR` in `scratch`, and, without the runner's, private caches there too.
fn isolated(cx: &Context, scratch: &Path) -> BTreeMap<String, String> {
    let mut environment = cx.environment(&[]);
    // Windows spells it `Path`, as it was received: one `PATH`, which both lookups here read.
    if let Some(name) = environment.keys().find(|name| name.eq_ignore_ascii_case("PATH")).cloned()
        && let Some(path) = environment.remove(&name)
    {
        environment.insert("PATH".into(), path);
    }
    environment.retain(|name, _| !name.starts_with("GO") || ["GOCACHE", "GOMODCACHE"].contains(&name.as_str()));
    let private = |name: &str| scratch.join(name).to_string_lossy().into_owned();
    environment.entry("GOCACHE".into()).or_insert_with(|| private("cache"));
    environment.entry("GOMODCACHE".into()).or_insert_with(|| private("mod"));
    environment.insert("GOPATH".into(), private("path"));
    environment.insert("GOTMPDIR".into(), scratch.to_string_lossy().into_owned());
    environment.extend(ISOLATION.map(|(name, value)| (name.to_owned(), value.to_owned())));
    environment
}

/// The machine's Go, at least [`MINIMUM_GO`]: the first `go` on `PATH`, which says its version in `environment`, run in
/// the module's directory, `helper`.
fn machine_go(cx: &Context, extractor: &str, helper: &Path, environment: &BTreeMap<String, String>) -> Result<PathBuf> {
    let (major, minor) = MINIMUM_GO;
    let missing = |reason: String| {
        fail(
            format!("{extractor} needs Go {major}.{minor} or newer on PATH, which runs its program: install Go"),
            Some(Diagnostic::new(format!(
                "`{extractor}` runs its program with the machine's Go {major}.{minor} or newer: {reason}"
            ))),
        )
    };
    let go = resolve(GO, environment.get("PATH").map(String::as_str)).map_err(|error| missing(format!("{error:#}")))?;
    let output = cx
        .tool(go.to_string_lossy())
        .args(["env", "GOVERSION"])
        .dir(helper)
        .env_clear()
        .envs(environment.clone())
        .skip_trust_check()
        .run_reporting()
        .map_err(|_| missing(format!("{} didn't run", go.display())))?;
    match go_version(&output.stdout) {
        Some(found) if found >= MINIMUM_GO => Ok(go),
        Some((found_major, found_minor)) => Err(missing(format!("{} is Go {found_major}.{found_minor}", go.display()))),
        None => Err(missing(format!("{} didn't say its version", go.display()))),
    }
}

/// Why `extractor`'s program failed: the failure it reported, else that it failed, its error the first one, whose whole
/// text is in the run's log.
fn program_failure(extractor: &str, error: anyhow::Error) -> anyhow::Error {
    if error.chain().any(|cause| cause.is::<Failed>()) {
        return error;
    }
    fail(
        format!("The {extractor} program failed: the run's log says why"),
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The search path the program runs with: the directory of the machine's `git`, or, without one, a search path that
/// searches nothing ([`projections_extractor_sdk::programs::NO_SEARCH_PATH`]), never an empty one, which Unix reads as
/// the directory the program runs in.
fn program_path(git: Option<&Path>) -> String {
    git.and_then(Path::parent).map_or_else(
        || projections_extractor_sdk::programs::NO_SEARCH_PATH.to_owned(),
        |directory| directory.to_string_lossy().into_owned(),
    )
}

/// The first file named `program` on `path`, as an absolute path, found as the runner finds a program
/// ([`programs::search`]): never in a relative directory of `path`, and on Windows as its `.exe`.
fn resolve(program: &str, path: Option<&str>) -> Result<PathBuf> {
    let name = if cfg!(windows) && programs::is_bare(program) {
        format!("{program}.exe")
    } else {
        program.to_owned()
    };
    match programs::search(&name, std::ffi::OsStr::new(path.unwrap_or_default()), cfg!(windows), Some(&[])) {
        Some(file) => Ok(file),
        None => bail!("{program} isn't on PATH"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// A script at `file` that may run.
    #[cfg(unix)]
    fn script(file: &Path) {
        use std::os::unix::fs::PermissionsExt;
        fs::write(file, "#!/bin/sh\n").unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn without_git_the_program_searches_nothing() {
        assert_eq!(super::program_path(None), projections_extractor_sdk::programs::NO_SEARCH_PATH);
        let git = Path::new("/usr/bin").join("git");
        assert_eq!(super::program_path(Some(&git)), Path::new("/usr/bin").to_string_lossy());
    }

    #[cfg(unix)]
    #[test]
    fn go_is_the_first_on_path_never_through_a_relative_entry() {
        let scratch = Scratch::temporary("go-resolve").unwrap();
        let base = scratch.0.canonicalize().unwrap();
        let (first, tools) = (base.join("first"), base.join("tools"));
        fs::create_dir_all(&first).unwrap();
        fs::create_dir_all(&tools).unwrap();
        script(&first.join("go"));
        script(&tools.join("go"));
        let path = std::env::join_paths([first.clone(), tools.clone()]).unwrap();
        assert_eq!(resolve("go", path.to_str()).unwrap(), first.join("go"));
        assert!(resolve("go", Some("first")).is_err());
        let error = resolve("go", None).unwrap_err();
        assert_eq!(format!("{error}"), "go isn't on PATH");
    }
}
