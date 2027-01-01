//! Interim (`.decisions/0102-built-ins-bundled-until-their-package-publishes.md`): the bridge from a Rust built-in to its Ruby
//! extractor, deleted when the Ruby extractors publish to RubyGems and move out of the CLI.
//!
//! A Ruby built-in is a program (`packages/extractors/sdk-ruby/cmd/<id>/main.rb`) composing its library's defaults, as a
//! team's own extractor composes them. [`run`] runs it with the machine's Ruby ([`LAUNCHER`] on `PATH`, never one the
//! examined repository holds), isolated, with the Ruby SDK (`packages/extractors/sdk-ruby/lib`) and the built-in's
//! libraries first on its load path, and the request on stdin. Its extraction is read again here with `serde_json`,
//! its exact numbers as the numbers they are (`numbers::read_written`), so its numbers are what a Rust built-in writes.

mod interpreter;

pub use interpreter::LAUNCHER;

use anyhow::{Context as _, Result};
use projections_extractor_sdk::{Context, Diagnostic, Failed, Scratch, exported, fail, launch, numbers, programs, take_warnings};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Where an installed distribution keeps the Ruby SDK's library (`githubnext/projections.rb` and its files), relative to
/// its helper directory: `packages/extractors/sdk-ruby/lib`.
pub const SDK_ASSET: &str = "helpers/ruby-sdk";

/// Where an installed distribution keeps the Ruby built-ins' libraries and programs, relative to its helper directory:
/// `packages/extractors/sdk-ruby`'s `cmd` and each library's gem.
pub const EXTRACTORS_ASSET: &str = "helpers/ruby-extractors";

/// The oldest Ruby the SDK and the libraries run on.
pub const MINIMUM_RUBY: (u64, u64) = (3, 3);

/// What asks Ruby its version, without RubyGems or `RUBYOPT`, so it loads nothing but itself.
pub const VERSION_PROBE: [&str; 3] = ["--disable=gems,rubyopt", "-e", "print RUBY_VERSION.split('.').first(2).join('.')"];

/// The file the program reads the revision's files from (`repository.files.file`), in the run's own directory.
const LISTING: &str = "files.json";

/// The repository mode of a commit read from Git's object store, which the program lists itself.
const GIT_OBJECTS: &str = "git-objects";

/// Where Git's own programs and templates are, which the runner gives a built-in that reads Git objects
/// (`docs/contracts/extractor-environment.md`): the program, which lists and reads them with `git`, gets them too, as
/// the Rust SDK's reader in this process has them.
const GIT_INSTALLATION: [&str; 2] = ["GIT_EXEC_PATH", "GIT_TEMPLATE_DIR"];

/// The options a program runs with: `RUBYOPT` and the gems Ruby loads for itself (`did_you_mean`, `error_highlight`,
/// `syntax_suggest`) off, and its standard streams and source UTF-8. RubyGems stays on, for the standard library's
/// bundled gems (Fiddle, from Ruby 3.5), from the machine's own gem directories: the environment names none of the
/// repository's ([`SCRUBBED`]).
const ISOLATED: [&str; 2] = ["--disable=rubyopt,did_you_mean,error_highlight,syntax_suggest", "--encoding=UTF-8"];

/// The variables that would make Ruby load what they name before the program: libraries (`RUBYLIB`), options
/// (`RUBYOPT`), a Gemfile's gems (`RUBYGEMS_GEMDEPS`, `BUNDLE_GEMFILE`) or gem directories (`GEM_HOME`, `GEM_PATH`).
/// The program never gets them, even granted: it runs only the SDK, its libraries and Ruby's own.
const SCRUBBED: [&str; 6] = ["RUBYLIB", "RUBYOPT", "RUBYGEMS_GEMDEPS", "BUNDLE_GEMFILE", "GEM_HOME", "GEM_PATH"];

/// The deepest a program's extraction may nest: a value as deep as serde_json reads one on its own (127 levels), such as
/// a JSON default, inside the extraction's objects and arrays, with room to spare; read with the recursion limit off, so
/// bounded here.
const MAX_NESTING: usize = 192;

/// A Ruby built-in: what [`run`] runs, and what its extraction must be.
pub struct Program {
    /// The built-in's ID, which names its program, `cmd/<id>/main.rb`.
    pub id: &'static str,
    /// The `lib` directories, in `packages/extractors/sdk-ruby`, of the libraries its program requires (`rails/lib`).
    pub libraries: &'static [&'static str],
    /// The schema of its extraction.
    pub schema: &'static str,
    /// Checks the extraction beyond its envelope.
    pub validate: fn(&Value) -> Result<()>,
}

/// The extraction `program` writes for the revision `cx` examines: its program run with the machine's Ruby, isolated
/// ([`ISOLATED`], [`SCRUBBED`]), the request on stdin, its warnings reported to `cx` and its failure report read as its
/// failure.
pub fn run(cx: &Context, program: &Program) -> Result<Value> {
    let (main, path) = located(cx, program)?;
    // The program runs in its own directory, never the repository.
    let scratch = Scratch::temporary("ruby")?;
    let (mut environment, search) = confined(cx)?;
    let ruby = machine_ruby(cx, program.id, &scratch.0, search.as_deref(), &environment)?;
    let mut request = cx.request().clone();
    // A revision on disk is listed as this context lists it, whoever made the request, and so is any whose files the
    // caller gave ([`Context::files_given`]). A commit's Git objects are otherwise listed by the program itself, from
    // the same tree, as the Ruby SDK reads them: it needs their object IDs, so listing them here too would scan the
    // whole tree twice.
    if cx.mode() != GIT_OBJECTS || cx.files_given() {
        let listing = scratch.0.join(LISTING);
        std::fs::write(&listing, serde_json::to_vec(cx.repository_files()?)?)?;
        request["repository"]["files"]["file"] = json!(listing.to_string_lossy());
    }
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
        .tool(ruby.to_string_lossy())
        .args(ISOLATED)
        .args(path.iter().map(|directory| format!("-I{}", directory.to_string_lossy())))
        .arg(main.to_string_lossy())
        .dir(&scratch.0)
        .stdin(serde_json::to_string(&request)?)
        .env_clear()
        .envs(environment)
        .skip_trust_check()
        .run_reporting()
        .map_err(|error| program_failure(program.id, error))?;
    let mut value = written(&output.stdout).with_context(|| format!("The {} program did not write an extraction", program.id))?;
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

/// The extraction a program wrote, `text`. A value in it may nest as deep as serde_json reads one on its own, as a Rust
/// built-in read it (a JSON default, which `rails-schema` keeps as its literal past that), inside the extraction's own
/// objects and arrays, so it is read past serde_json's recursion limit, within [`MAX_NESTING`].
fn written(text: &str) -> Result<Value> {
    use serde::Deserialize as _;

    let nesting = nesting(text);
    anyhow::ensure!(nesting <= MAX_NESTING, "its JSON nests {nesting} levels, more than {MAX_NESTING}");
    let mut deserializer = serde_json::Deserializer::from_str(text);
    deserializer.disable_recursion_limit();
    let value = Value::deserialize(&mut deserializer)?;
    deserializer.end()?;
    Ok(value)
}

/// How deep the arrays and objects of the JSON `text` nest, read without parsing it.
fn nesting(text: &str) -> usize {
    let (mut depth, mut deepest, mut string, mut escaped) = (0usize, 0usize, false, false);
    for byte in text.bytes() {
        if string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                string = false;
            }
        } else if byte == b'"' {
            string = true;
        } else if byte == b'[' || byte == b'{' {
            depth += 1;
            deepest = deepest.max(depth);
        } else if byte == b']' || byte == b'}' {
            depth = depth.saturating_sub(1);
        }
    }
    deepest
}

/// The environment the program and Ruby's version probe run with ([`environment`]), and the extractor's own `PATH`, which
/// Ruby is found on in its order ([`machine_ruby`]). The SDK runs Git to read a commit from Git objects, and a version
/// manager's `ruby` its own tools, by name: they search only `PATH`'s absolute directories outside the repository, Git's
/// first, every other spelling of `PATH` removed, and the SDK starts Git by the path `PROJECTIONS_GIT` names
/// ([`programs::confine`]). On Windows, `PATHEXT` names `.exe` alone.
fn confined(cx: &Context) -> Result<(BTreeMap<String, String>, Option<String>)> {
    let mut environment = environment(cx)?;
    let search = programs::path_of(&environment, cfg!(windows)).map(|path| path.to_string_lossy().into_owned());
    programs::confine(cx, &mut environment, &[programs::GIT])?;
    if cfg!(windows) {
        environment.retain(|name, _| !name.eq_ignore_ascii_case("PATHEXT"));
        environment.insert("PATHEXT".into(), ".EXE".into());
    }
    Ok((environment, search))
}

/// The environment Ruby runs with: the extractor's, with the variables the definition grants, and for a commit read from
/// Git objects [`GIT_INSTALLATION`], but [`SCRUBBED`].
fn environment(cx: &Context) -> Result<BTreeMap<String, String>> {
    let mut names = cx.granted()?;
    if cx.mode() == GIT_OBJECTS {
        names.extend(GIT_INSTALLATION.map(str::to_owned));
    }
    let mut environment = cx.environment(&names);
    environment.retain(|name, _| !SCRUBBED.iter().any(|scrubbed| scrubbed.eq_ignore_ascii_case(name)));
    Ok(environment)
}

/// The directories of `path` outside `repositories` (canonical) that a program run without trust may search: the
/// absolute ones outside every one of them ([`programs::kept_directories`]).
fn kept(path: Option<&str>, repositories: &[PathBuf]) -> Vec<PathBuf> {
    let excluded: Vec<&Path> = repositories.iter().map(PathBuf::as_path).collect();
    programs::kept_directories(std::ffi::OsStr::new(path.unwrap_or_default()), &excluded, cfg!(windows))
}

/// The `PATH` `projections doctor` asks the machine's Ruby its version with, from `path`, for a repository at
/// `repositories` (canonical): only the directories [`kept`] keeps, as the bridge's probe searches
/// ([`programs::confine`]), so a version manager's `ruby` (a script that runs `rbenv` or `asdf` by name) finds nothing
/// the repository holds.
pub fn probe_path(path: Option<&str>, repositories: &[PathBuf]) -> String {
    let kept = std::env::join_paths(kept(path, repositories))
        .ok()
        .and_then(|path| path.into_string().ok())
        .unwrap_or_default();
    // With nothing kept, a search path that searches nothing, never an empty one, which Unix reads as where it runs.
    projections_extractor_sdk::programs::or_no_search_path(kept)
}

/// `program`'s `main.rb` and the directories it requires from, first on its load path: the SDK's, then each library's.
/// An installed distribution keeps them in its helper directory, and a source checkout in `packages/extractors`.
fn located(cx: &Context, program: &Program) -> Result<(PathBuf, Vec<PathBuf>)> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("sdk-ruby");
    let sdk = cx.helper(SDK_ASSET, source.join("lib"))?;
    let extractors = cx.helper(EXTRACTORS_ASSET, source)?;
    let main = extractors.join("cmd").join(program.id).join("main.rb");
    let mut path = vec![sdk.clone()];
    path.extend(program.libraries.iter().map(|library| extractors.join(library)));
    let missing = [sdk.join("githubnext").join("projections.rb"), main.clone()]
        .into_iter()
        .chain(path[1..].iter().cloned())
        .find(|needed| !needed.exists());
    let Some(missing) = missing else {
        return Ok((main, path));
    };
    Err(fail(
        "This Projections distribution lacks the Ruby built-ins' programs: install Projections again",
        Some(Diagnostic::new(format!(
            "`{}` runs its Ruby program with the Ruby SDK, which this distribution lacks ({} is missing)",
            program.id,
            missing.display()
        ))),
    ))
}

/// The machine's Ruby, at least [`MINIMUM_RUBY`]: [`LAUNCHER`] on `path`, the extractor's own `PATH`, outside the
/// examined repository ([`ready`]), asked its version with `environment`, the one the program runs with.
fn machine_ruby(cx: &Context, id: &str, directory: &Path, path: Option<&str>, environment: &BTreeMap<String, String>) -> Result<PathBuf> {
    let (major, minimum) = MINIMUM_RUBY;
    let probe = |file: &Path| {
        cx.tool(file.to_string_lossy())
            .args(VERSION_PROBE)
            .dir(directory)
            .env_clear()
            .envs(environment.clone())
            .skip_trust_check()
            .run_reporting()
            .ok()
            .map(|output| output.stdout)
    };
    ready(path, &interpreter::repositories(cx), probe).map_err(|reason| {
        fail(
            format!("{id} needs Ruby {major}.{minimum} or newer on PATH, which runs its program: install Ruby"),
            Some(Diagnostic::new(format!(
                "`{id}` runs its program with the machine's Ruby {major}.{minimum} or newer, but {reason}; install Ruby on PATH, outside the repository"
            ))),
        )
    })
}

/// The Ruby a built-in's program runs with: [`LAUNCHER`], the first on `path` outside `repositories` (canonical
/// directories), when it is at least [`MINIMUM_RUBY`]; else why not (`ruby is Ruby 3.2`). `probe` runs a Ruby with
/// [`VERSION_PROBE`] and answers what it printed, `None` when it didn't run. The bridge runs its program with the Ruby
/// this finds, and `projections doctor` and `explore` say what this does before an extraction would fail.
pub fn ready(
    path: Option<&str>,
    repositories: &[PathBuf],
    probe: impl FnOnce(&Path) -> Option<String>,
) -> std::result::Result<PathBuf, String> {
    let file = interpreter::resolve(LAUNCHER, path, repositories).map_err(|error| format!("{error:#}"))?;
    match probe(&file).map(|output| version(&output)) {
        Some(Some(found)) if found >= MINIMUM_RUBY => Ok(file),
        Some(Some((major, minor))) => Err(format!("{LAUNCHER} is Ruby {major}.{minor}")),
        Some(None) => Err(format!("{LAUNCHER} didn't say its version")),
        None => Err(format!("{LAUNCHER} didn't run")),
    }
}

/// Major and minor version from what [`VERSION_PROBE`] prints (`3.3`).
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
