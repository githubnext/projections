//! Running a Java built-in's program with the machine's Java, for a built-in that runs none of the examined
//! repository's code (`jpa-schema`): [`run_machine_program`].
//!
//! The `java` that runs is the first on `PATH`, as `go-support` finds the machine's Go and `python-support` the
//! machine's Python. It runs in a directory of its own, not the repository's, with the extractor's base environment and
//! none of its grants, so no `JAVA_TOOL_OPTIONS`, `JDK_JAVA_OPTIONS` or `CLASSPATH` reaches it, and its `PATH` holds only
//! the absolute directories of the extractor's. The program reads the revision's files as the runner lists them,
//! through the Java SDK.

use crate::{Program, TOO_OLD, jar};
use anyhow::{Context as _, Result, bail};
use projections_extractor_sdk::{Context, Diagnostic, Failed, Failure, Scratch, exported, fail, parse_json, programs, take_warnings};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The program that runs a built-in's jar, found on `PATH`.
pub const JAVA: &str = "java";

/// The file the program reads the revision's files from (`repository.files.file`), in the run's own directory.
const LISTING: &str = "files.json";

/// What the macOS `java` launcher says when no Java is installed.
const NO_RUNTIME: &str = "Unable to locate a Java Runtime";

/// The extraction `program` draws of the revision `cx` examines, run with the machine's Java (see the module's
/// documentation), the request on stdin and the revision's files listed for it: its warnings reported to `cx` and its
/// failure report read as its failure. Interim, until the Java extractors publish to Maven Central
/// (`.decisions/0102-built-ins-bundled-until-their-package-publishes.md`).
pub fn run_machine_program(cx: &Context, program: &Program) -> Result<Value> {
    let jar = jar(cx, program)?;
    let scratch = Scratch::temporary("java")?;
    let (environment, path) = isolated(cx);
    let java = resolve(JAVA, path.as_deref()).map_err(|error| missing_java(program.id, &format!("{error:#}")))?;
    let listing = scratch.0.join(LISTING);
    std::fs::write(&listing, serde_json::to_vec(cx.repository_files()?)?)?;
    let mut request = cx.request().clone();
    request["repository"]["files"]["file"] = json!(listing.to_string_lossy());
    // The program writes its extraction to stdout, which this reads: the request's result file is this process's own.
    if let Some(fields) = request.as_object_mut() {
        fields.remove("result");
    }
    let output = cx
        .tool(java.to_string_lossy())
        .arg(format!("-Djava.io.tmpdir={}", scratch.0.display()))
        .arg("-jar")
        .arg(jar.to_string_lossy())
        .dir(&scratch.0)
        .stdin(serde_json::to_string(&request)?)
        .env_clear()
        .envs(environment)
        .skip_trust_check()
        .run_reporting()
        .map_err(|error| program_failure(program.id, &java, error))?;
    let mut value = parse_json(&output.stdout).with_context(|| format!("The {} program did not write an extraction", program.id))?;
    if let Some(object) = value.as_object_mut() {
        for warning in take_warnings(object) {
            cx.warn(warning);
        }
    }
    exported(value, program.schema)
}

/// The environment the program's Java runs in, the extractor's base environment without its grants, its `PATH` only
/// its absolute directories; and the `PATH` it was given, which `java` is found on.
fn isolated(cx: &Context) -> (BTreeMap<String, String>, Option<String>) {
    let mut environment = cx.environment(&[]);
    // Windows spells it `Path`, as it was received: one `PATH`, which the program's lookups read.
    let name = environment.keys().find(|name| name.eq_ignore_ascii_case("PATH")).cloned();
    let path = name.and_then(|name| environment.remove(&name));
    if let Some(path) = path.as_deref() {
        environment.insert("PATH".into(), absolute(path));
    }
    (environment, path)
}

/// `path` with only its absolute directories ([`programs::absolute_directories`]); with none left, or one `PATH` can't
/// hold, a search path that searches nothing ([`programs::NO_SEARCH_PATH`]), never an empty one, which Unix reads as
/// where it runs.
fn absolute(path: &str) -> String {
    let kept = std::env::join_paths(programs::absolute_directories(std::ffi::OsStr::new(path)))
        .map(|kept| kept.to_string_lossy().into_owned())
        .unwrap_or_default();
    programs::or_no_search_path(kept)
}

/// The failure of a machine without a Java the program can run on, for `reason`.
fn missing_java(id: &str, reason: &str) -> anyhow::Error {
    fail(
        format!("{id} needs Java 17 or newer on PATH, which runs its program: install a JDK or JRE 17 or newer"),
        Some(Diagnostic::new(format!(
            "`{id}` runs its program with the machine's Java 17 or newer: {reason}"
        ))),
    )
}

/// Why `id`'s program, run by `java`, failed: the failure it reported; a `java` that can't be run, or is older than
/// Java 17, as the requirement it is; else that it failed, its error the first one, whose whole text is in the run's log.
fn program_failure(id: &str, java: &Path, error: anyhow::Error) -> anyhow::Error {
    if error.chain().any(|cause| cause.is::<Failed>()) {
        return error;
    }
    let stderr = error
        .chain()
        .find_map(|cause| cause.downcast_ref::<Failure>())
        .map(|failure| String::from_utf8_lossy(&failure.stderr).into_owned())
        .unwrap_or_default();
    let java = java.display();
    if crate::missing(&error) || stderr.contains(NO_RUNTIME) {
        missing_java(id, &format!("{java} could not run"))
    } else if stderr.contains(TOO_OLD) {
        missing_java(id, &format!("{java} is older than Java 17"))
    } else {
        fail(
            format!("The {id} program failed: the run's log says why"),
            Some(Diagnostic::new(format!("{error:#}"))),
        )
    }
}

/// The `java` [`run_machine_program`] runs, found on `path`: the first there, so `projections doctor` and `explore` ask
/// the same one its version.
pub fn machine_java(path: Option<&str>) -> Result<PathBuf> {
    resolve(JAVA, path)
}

/// The `PATH` [`run_machine_program`] gives its `java`, from `path`: so whatever asks that `java` its version runs it as
/// the built-in does.
pub fn machine_path(path: &str) -> String {
    absolute(path)
}

/// The first file named `program` on `path`, as an absolute path, found as the runner finds a program
/// ([`programs::search`]): never in a relative directory of `path` (the program runs in a directory of its own), and on
/// Windows as its `.exe`.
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

// The tests start scripts as `java`, which only Unix runs as they are.
#[cfg(all(test, unix))]
mod tests;
