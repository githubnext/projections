//! The core of the `container-images` built-in, public so a team composes its own conventions on top of it rather than
//! fork it: the build stages a repository's Containerfiles (and Dockerfiles) declare, the images they start from, the
//! files they download and how each is checked, and the packages they install, as `architecture/v0`.
//!
//! Nothing runs and nothing is fetched: each file is parsed ([`parse`], with `tree-sitter-containerfile`) into a plain
//! typed model ([`Containerfile`]), each `RUN` split into the commands its shell would run (with `brush-parser`), and
//! variables expanded only from the defaults the file itself declares.
//!
//! The built-in is [`defaults`], a composition of named stages over an [`Image`], each made by its factory:
//! [`base_images`], [`copies`], [`registries`], [`curl_downloads`], [`add_downloads`], [`apt_packages`] and
//! [`apk_packages`] ([`STAGE_BASE_IMAGES`] and the rest). Every recognizer is a pure function from a read file to
//! [`Fact`]s ([`recognizers`]); a team's idiom is one more, made a stage with [`recognizer`]. The definition's inputs
//! are read once, into [`Options`]. [`run`] runs a composition as an extractor.
//!
//! ```no_run
//! use projections_extractor_containerfile::{At, Download, Fact, STAGE_CURL_DOWNLOADS, defaults, recognizer, recognizers};
//!
//! fn main() -> std::process::ExitCode {
//!     // `RUN ./tools/install.sh <tool> <version> <sha256>`: the team's wrapper downloads and checks each tool.
//!     let installs = recognizer("install-script", |file| {
//!         let mut facts = vec![];
//!         for (stage, instruction) in recognizers::instructions(file) {
//!             for command in instruction.run.iter().flat_map(|pipeline| &pipeline.commands) {
//!                 if let [script, tool, version, sum] = &command.words[..]
//!                     && script.ends_with("tools/install.sh")
//!                 {
//!                     facts.push(Fact::Download(Download {
//!                         at: At::new(file, stage, instruction.line),
//!                         name: tool.clone(),
//!                         version: Some(version.clone()),
//!                         checked: true,
//!                         checksum: Some(format!("sha256:{sum}")),
//!                         via: "tools/install.sh".into(),
//!                         ..Download::default()
//!                     }));
//!                 }
//!             }
//!         }
//!         facts
//!     });
//!     projections_extractor_containerfile::run(|options| defaults(options).after(STAGE_CURL_DOWNLOADS, [installs]))
//! }
//! ```

mod expand;
mod image;
pub mod manifests;
mod model;
mod options;
mod parse;
mod pipeline;
pub mod recognizers;
mod shell;

pub use expand::{MAX_EXPANDED, MAX_FILE_EXPANDED};
pub use image::{At, Download, Fact, Image, Package, image_id, pin, stage_id};
pub use model::{BuildStage, Containerfile, Flag, FromInstruction, ImageReference, Instruction, ShellCommand, ShellPipeline, Variable};
pub use options::{Options, options};
pub use parse::{SyntaxError, parse};
pub use pipeline::{
    Pipeline, STAGE_ADD_DOWNLOADS, STAGE_APK_PACKAGES, STAGE_APT_PACKAGES, STAGE_BASE_IMAGES, STAGE_COPIES, STAGE_CURL_DOWNLOADS,
    STAGE_MANIFESTS, STAGE_REGISTRIES, Stage, add_downloads, apk_packages, apt_packages, base_images, copies, curl_downloads, defaults,
    manifests, recognizer, registries,
};

use anyhow::Result;
use projections_extractor_sdk::{Context, Diagnostic, Failed, fail, glob};
use regex::Regex;
use serde_json::Value;
use std::process::ExitCode;

/// The built-in's name, which [`run`] reports its failures under.
pub const EXTRACTOR: &str = "container-images";

/// The files read when `inputs.paths` names none.
pub const DEFAULT_PATHS: [&str; 6] = [
    "**/Dockerfile",
    "**/Dockerfile.*",
    "**/*.Dockerfile",
    "**/*.dockerfile",
    "**/Containerfile",
    "**/Containerfile.*",
];

/// What the reader always leaves out, listed in `metadata.limitations`.
pub const LIMITATIONS: [&str; 5] = [
    "This is what the Containerfiles declare, not a built image: build arguments passed at build time, what a base image already contains and the image's layers and sizes aren't shown.",
    "Variables are expanded only from the defaults ARG and ENV declare in the file; one without a default reads as written.",
    "RUN commands inside if, for, while and case aren't read, and only the downloads and package installs the recognizers know are shown.",
    "A download's name is its file's name without version or extension, so renaming the file shows as a download removed and another added.",
    "A RUN in exec form (RUN [\"curl\", …]) isn't read, and one after SHELL is read as sh reads it, so what PowerShell or cmd runs (Invoke-WebRequest, curl.exe) isn't shown.",
];

/// When manifests are looked up (`inputs.manifestsPath`), the first of [`LIMITATIONS`] in place of
/// its first, and the second after it.
pub const LOOKED_UP: [&str; 2] = [
    "This is what the Containerfiles declare, not a built image: build arguments passed at build time and what a base image already contains aren't shown.",
    "Layers and sizes are shown only for base images pinned by a sha256 digest whose manifest was found and matches it; one pinned by tag or not at all shows none.",
];

/// The `architecture/v0` extraction `pipeline` makes of `files`, read.
pub fn extract(files: Vec<Containerfile>, pipeline: Pipeline) -> Result<Value> {
    pipeline.check()?;
    let mut image = Image::new(files);
    pipeline.run(&mut image)?;
    Ok(image.into_extraction())
}

/// Each glob of `patterns`, compiled.
fn compiled<S: AsRef<str>>(patterns: &[S]) -> Result<Vec<Regex>> {
    patterns.iter().map(|pattern| glob(pattern.as_ref())).collect()
}

/// The Containerfiles `options` select at the revision `cx` examines, read, and a note for each the grammar rejects,
/// left out rather than failing the rest: it names the file and the line, never the text.
fn read(cx: &Context, options: &Options) -> Result<(Vec<Containerfile>, Vec<String>)> {
    let exclude = compiled(&options.exclude).map_err(|error| {
        options::invalid(
            "inputs.exclude isn't a list of globs: set it to the globs of the files to leave out",
            &error,
        )
    })?;
    // What is left out is never the subject: excluding every Containerfile makes the extraction absent, not empty.
    let files: Vec<String> = cx
        .files()?
        .iter()
        .filter(|file| !is_ignore_file(file) && !exclude.iter().any(|glob| glob.is_match(file)))
        .cloned()
        .collect();
    let files = &files;
    let include = match &options.paths {
        Some(patterns) => {
            for pattern in patterns {
                cx.subject_matches(pattern, files)?;
            }
            compiled(patterns).map_err(|error| {
                options::invalid(
                    "inputs.paths isn't a list of globs: set it to the globs of the Containerfiles to read",
                    &error,
                )
            })?
        }
        None => {
            cx.subject_matches_any(&DEFAULT_PATHS, files)?;
            compiled(&DEFAULT_PATHS)?
        }
    };
    let mut read = vec![];
    let mut unread = vec![];
    for file in files {
        if !include.iter().any(|glob| glob.is_match(file)) {
            continue;
        }
        let source = cx.read_source(file).map_err(|error| unreadable(file, error))?;
        match parse(file, &source) {
            Ok(parsed) => read.push(parsed),
            Err(error) => match error.downcast_ref::<SyntaxError>() {
                Some(syntax) => unread.push(format!("{file}, whose {syntax}")),
                None => return Err(unreadable(file, error)),
            },
        }
    }
    read.sort_by(|a, b| a.path.cmp(&b.path));
    Ok((read, unread))
}

/// Whether `path` is the ignore file a builder reads beside a Containerfile (`Dockerfile.dockerignore`,
/// `Containerfile.containerignore`), which `Dockerfile.*` matches but which isn't one.
fn is_ignore_file(path: &str) -> bool {
    path.ends_with(".dockerignore") || path.ends_with(".containerignore")
}

/// The failure of a Containerfile at `path` that can't be read at all (not UTF-8, too large): one the grammar rejects
/// is skipped instead.
fn unreadable(path: &str, error: anyhow::Error) -> anyhow::Error {
    if error.chain().any(|cause| cause.is::<Failed>()) {
        return error;
    }
    fail(
        "A Containerfile can't be read: check that it is UTF-8 text, or leave it out with inputs.exclude",
        Some(Diagnostic::new(format!("{error:#}")).at(path, None)),
    )
}

/// The extraction `compose(options)` makes of the Containerfiles the definition selects, at the revision `cx`
/// examines: absent, without entities, when the revision has none of them. What was skipped, a file the grammar
/// rejects included, is a warning ([`Context::warn`]); [`extract`], without a run, lists it in the limitations. With
/// `inputs.manifestsPath`, it reads the manifests saved there once, running nothing.
pub fn collect(cx: &Context, compose: impl FnOnce(&Options) -> Pipeline) -> Result<Value> {
    let options = options(cx.definition())?;
    // The composition is checked before anything is read, so a file that can't be read doesn't hide its failure.
    let pipeline = compose(&options);
    pipeline.check()?;
    let (files, unread) = read(cx, &options)?;
    let lookups = manifests::lookups(&files);
    let mut image = Image::new(files);
    image.skipped.splice(0..0, unread);
    image.manifests = match &options.manifests_path {
        None => None,
        Some(folder) => Some(manifests::gather(&lookups, |_, digest| saved(cx, folder, digest))?),
    };
    if let Some(manifests) = &image.manifests {
        image.skipped.extend(manifests.notes.iter().cloned());
    }
    pipeline.run(&mut image)?;
    // Each is a warning, which the runner records among the saved extraction's limitations.
    for note in std::mem::take(&mut image.skipped) {
        cx.warn(Diagnostic::new(format!("Skipped {note}.")));
    }
    Ok(image.into_extraction())
}

/// The bytes of the manifest `digest` saved in `folder` as `sha256/<hex>`, read once; a file of the revision only,
/// never through a symlink, and at most one byte past [`manifests::MAX_MANIFEST_BYTES`], which then names it too large.
fn saved(cx: &Context, folder: &str, digest: &str) -> Result<std::result::Result<Vec<u8>, manifests::Unusable>> {
    use manifests::{MAX_MANIFEST_BYTES, Unusable};
    // The lookups and an index's children are sha256 digests ([`manifests::is_sha256`]): the path is the folder's.
    let Some(hex) = digest.strip_prefix("sha256:").filter(|_| manifests::is_sha256(digest)) else {
        return Ok(Err(Unusable::Missing("which isn't a sha256 digest".into())));
    };
    let path = if folder == "." {
        format!("sha256/{hex}")
    } else {
        format!("{folder}/sha256/{hex}")
    };
    if cx.files()?.binary_search(&path).is_err() {
        return Ok(Err(Unusable::Missing("which inputs.manifestsPath doesn't hold".into())));
    }
    Ok(cx
        .read_bytes(&path, MAX_MANIFEST_BYTES + 1)
        .map_err(|_| Unusable::Missing(format!("which isn't a regular file of at most {MAX_MANIFEST_BYTES} bytes"))))
}

/// Runs `compose(options)` as an extractor process: reads the request on stdin and writes the extraction on stdout (see
/// [`projections_extractor_sdk::run`]). The built-in is `run(defaults)`.
pub fn run(compose: impl FnOnce(&Options) -> Pipeline) -> ExitCode {
    projections_extractor_sdk::run(EXTRACTOR, |cx| collect(cx, compose))
}
