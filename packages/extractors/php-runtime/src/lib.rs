//! Interim (`.decisions/0102-built-ins-bundled-until-their-package-publishes.md`): the bridge from a Rust built-in to its PHP
//! extractor, deleted when the PHP extractors publish to Packagist and move out of the CLI.
//!
//! A PHP built-in is a program (`packages/extractors/sdk-php/cmd/<id>/main.php`) composing its library's defaults, as a
//! team's own extractor composes them. [`run`] runs it with the machine's PHP 8.3 or newer (`php` on `PATH`, never one
//! the examined repository holds), without php.ini (`-n`), so it runs on PHP's built-in extensions alone and nothing a
//! machine's configuration loads writes to its output. The request goes on stdin. Its extraction is read again here with
//! `serde_json`, its exact numbers as the numbers they are (`numbers::read_written`), so its numbers are what a Rust
//! built-in writes.

use anyhow::{Context as _, Result};
use projections_extractor_sdk::{Context, Diagnostic, Failed, Scratch, exported, fail, launch, numbers, programs, take_warnings};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Where an installed distribution keeps the PHP SDK and the PHP built-ins' libraries and programs, relative to its
/// helper directory: `packages/extractors/sdk-php`'s `autoload.php`, `src`, `cmd` and each library's directory.
pub const EXTRACTORS_ASSET: &str = "helpers/php-extractors";

/// The PHP the program runs on: the oldest the PHP SDK supports (`packages/extractors/sdk-php/README.md`, "Why it is
/// built this way").
pub const MINIMUM_PHP: (u64, u64) = (8, 3);

/// The machine's PHP, by name on `PATH`.
pub const PHP: &str = "php";

/// PHP's options for the program and for the version probe: no php.ini, so only PHP's built-in extensions load and no
/// debugger or profiler a machine enables writes to the output; no memory limit, as a Rust built-in had none.
const OPTIONS: [&str; 3] = ["-n", "-d", "memory_limit=-1"];

/// What asks PHP its version, as `8.3`.
const VERSION_PROBE: [&str; 2] = ["-r", "echo PHP_MAJOR_VERSION, '.', PHP_MINOR_VERSION;"];

/// The file the program reads the revision's files from (`repository.files.file`), in the run's own directory.
const LISTING: &str = "files.json";

/// A PHP built-in: what [`run`] runs, and what its extraction must be.
pub struct Program {
    /// The built-in's ID, which names its program, `cmd/<id>/main.php`.
    pub id: &'static str,
    /// The directories, in `packages/extractors/sdk-php`, of the libraries its program loads (`php-api`).
    pub libraries: &'static [&'static str],
    /// The schema of its extraction.
    pub schema: &'static str,
    /// Checks the extraction beyond its envelope.
    pub validate: fn(&Value) -> Result<()>,
}

/// The extraction `program` writes for the revision `cx` examines: its program run with the machine's PHP, the request
/// on stdin, its warnings reported to `cx` and its failure report read as its failure. The environment is the
/// extractor's, with the variables the definition grants as they are; its `PATH`, the version probe's too, holds only
/// absolute directories outside the repository, the one of the Git the SDK runs by name first ([`programs::confine`]).
pub fn run(cx: &Context, program: &Program) -> Result<Value> {
    let main = located(cx, program)?;
    // The program lists the revision's files as this context does, whoever made the request.
    let scratch = Scratch::temporary("php")?;
    // The run's own directory, never the repository's: PHP on Windows loads a library it lacks (its Visual C++ runtime)
    // from the directory it runs in. The program and the SDK find the project from the request, not from there.
    let directory = scratch.0.clone();
    // The SDK runs Git by name to read a commit from Git objects, and a version manager's shim its own tools: the probe
    // and the program search only `PATH`'s absolute directories outside the repository, Git's first.
    // PHP itself is found on the extractor's own `PATH`, in its order.
    let mut environment = cx.environment(&cx.granted()?);
    let path = search_path(&environment, cfg!(windows));
    programs::confine(cx, &mut environment, &[programs::GIT])?;
    let php = machine_php(cx, program.id, &directory, path.as_deref(), &environment)?;
    let listing = scratch.0.join(LISTING);
    std::fs::write(&listing, serde_json::to_vec(cx.repository_files()?)?)?;
    let mut request = cx.request().clone();
    request["repository"]["files"]["file"] = json!(listing.to_string_lossy());
    // The program writes its extraction to stdout, which this reads: the request's result file is this process's own.
    if let Some(fields) = request.as_object_mut() {
        fields.remove("result");
    }
    // The program reports what it started (its Git and tools) beside its extraction or failure report when this extractor
    // does.
    if launch::reporting() {
        environment.insert(launch::REPORT_STARTED.to_owned(), "1".to_owned());
    }
    let output = cx
        .tool(php.to_string_lossy())
        .args(OPTIONS)
        .arg(main.to_string_lossy())
        .dir(&directory)
        .stdin(serde_json::to_string(&request)?)
        .env_clear()
        .envs(environment)
        .skip_trust_check()
        .run_reporting()
        .map_err(|error| program_failure(program.id, error))?;
    let mut value: Value =
        serde_json::from_str(&output.stdout).with_context(|| format!("The {} program did not write an extraction", program.id))?;
    if let Some(object) = value.as_object_mut() {
        for warning in take_warnings(object) {
            cx.warn(warning);
        }
        launch::adopt_reported(object);
    }
    numbers::read_written(&mut value);
    let value = exported(value, program.schema)?;
    (program.validate)(&value)?;
    Ok(value)
}

/// `program`'s `main.php`, which loads the SDK and its libraries from beside it. An installed distribution keeps them in
/// its helper directory, and a source checkout in `packages/extractors/sdk-php`.
fn located(cx: &Context, program: &Program) -> Result<PathBuf> {
    let extractors = cx.helper(EXTRACTORS_ASSET, Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("sdk-php"))?;
    let main = extractors.join("cmd").join(program.id).join("main.php");
    let missing = [extractors.join("autoload.php"), main.clone()]
        .into_iter()
        .chain(
            program
                .libraries
                .iter()
                .map(|library| extractors.join(library).join("autoload.php")),
        )
        .find(|needed| !needed.exists());
    let Some(missing) = missing else {
        return Ok(main);
    };
    Err(fail(
        "This Projections distribution lacks the PHP built-ins' programs: install Projections again",
        Some(Diagnostic::new(format!(
            "`{}` runs its PHP program with the PHP SDK, which this distribution lacks ({} is missing)",
            program.id,
            missing.display()
        ))),
    ))
}

/// The machine's PHP, at least [`MINIMUM_PHP`]: `php` on the search path `path`, outside the examined repository, asked
/// its version with `environment`.
fn machine_php(
    cx: &Context,
    id: &str,
    directory: &Path,
    path: Option<&str>,
    environment: &std::collections::BTreeMap<String, String>,
) -> Result<PathBuf> {
    let repositories = projections_extractor_python_support::repositories(cx);
    let (major, minor) = MINIMUM_PHP;
    let reason = match projections_extractor_python_support::resolve(PHP, path, &repositories) {
        Err(error) => format!("{error:#}"),
        Ok(file) => {
            let probed = cx
                .tool(file.to_string_lossy())
                .args(["-n"])
                .args(VERSION_PROBE)
                .dir(directory)
                .env_clear()
                .envs(environment.clone())
                .skip_trust_check()
                .run_reporting();
            match probed.map(|output| version(&output.stdout)) {
                Ok(Some(found)) if found >= MINIMUM_PHP => return Ok(file),
                Ok(Some((major, minor))) => format!("{PHP} is PHP {major}.{minor}"),
                Ok(None) => format!("{PHP} didn't say its version"),
                Err(_) => format!("{PHP} didn't run"),
            }
        }
    };
    Err(fail(
        format!("{id} needs PHP {major}.{minor} or newer on PATH, which runs its program: install PHP"),
        Some(Diagnostic::new(format!(
            "`{id}` runs its program with the machine's PHP {major}.{minor} or newer, but {reason}; install PHP on PATH, outside the repository"
        ))),
    ))
}

/// The search path in `environment`, as a child given it sees it ([`programs::path_of`]): `PATH`, and on `windows`, whose
/// variable names ignore case, the last of its spellings (`PATH`, `Path`), as [`programs::confine`] reads it too.
fn search_path(environment: &std::collections::BTreeMap<String, String>, windows: bool) -> Option<String> {
    programs::path_of(environment, windows).map(|path| path.to_string_lossy().into_owned())
}

/// Major and minor version from what [`VERSION_PROBE`] prints (`8.3`).
fn version(output: &str) -> Option<(u64, u64)> {
    let (major, minor) = output.trim().split_once('.')?;
    Some((major.parse().ok()?, minor.parse().ok()?))
}

/// Why `id`'s program failed: the failure it reported, else that it failed, its error the first one, whose whole text
/// is in the run's log.
fn program_failure(id: &str, error: anyhow::Error) -> anyhow::Error {
    if error.downcast_ref::<Failed>().is_some() || error.chain().any(|cause| cause.is::<Failed>()) {
        return error;
    }
    fail(
        format!("The {id} program failed: the run's log says why"),
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

#[cfg(test)]
mod tests;
