//! A custom renderer named by its package (`"renderer": {"source": DIR}`): the package's own `renderer.json`
//! (`renderer-source/v0.json`) holds the manifest's fields and where the renderer's output comes from, either `output`,
//! output that's already there (a built directory, or a single HTML file), or `build: {command, output}`, a command the
//! team's own toolchain runs and the directory it writes. Running the command runs repository code, so it runs only
//! with trust. A definition's `{bundle}` is read as a package whose `output` is that directory.

use anyhow::{Context, Result, bail, ensure};
use serde_json::{Map, Value};

use crate::{artifact::fields, fixtures::renderer_manifest};

/// The file in a renderer's package that gives its manifest and output.
pub const SOURCE_FILE: &str = "renderer.json";
/// The largest `renderer.json` a package may have, in bytes.
pub const MAX_SOURCE_BYTES: usize = 1024 * 1024;
/// The longest path a renderer source names (`output`, `build.output`), in characters: `maxRendererSourcePathLength`.
const MAX_PATH: usize = 512;
/// The most arguments `build.command` has, the program included: `maxCommandArguments`.
const MAX_COMMAND_ARGUMENTS: usize = 256;
/// The fields that say where the output comes from, which the manifest a host reads leaves out.
const OUTPUT_FIELDS: [&str; 2] = ["output", "build"];

/// Where a definition's custom renderer is, repository-relative.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Location {
    /// A built bundle directory (`{bundle}`), holding `index.html` and `renderer.json`.
    Bundle(String),
    /// A renderer package (`{source}`), whose `renderer.json` says where its output is.
    Package(String),
}

impl Location {
    /// The directory it names.
    pub fn path(&self) -> &str {
        match self {
            Location::Bundle(path) | Location::Package(path) => path,
        }
    }
}

/// Where a definition's custom renderer is, or `None` for a built-in renderer. Its path is resolved against the
/// definition's project and must stay inside the repository.
pub fn location(definition: &Value) -> Result<Option<Location>> {
    let renderer = &definition["renderer"];
    if let Some(source) = renderer["source"].as_str() {
        return Ok(Some(Location::Package(crate::project::resolve(source)?)));
    }
    Ok(crate::project::renderer_bundle(definition)?.map(Location::Bundle))
}

/// The directory a definition's custom renderer names, as written (its `source` or `bundle`), for messages; empty for a
/// built-in renderer.
pub fn named(definition: &Value) -> &str {
    let renderer = &definition["renderer"];
    renderer["source"]
        .as_str()
        .or_else(|| renderer["bundle"].as_str())
        .unwrap_or_default()
}

/// Whether a definition names a custom renderer, by package or bundle. It's repository code, so it draws only with
/// trust.
pub fn is_custom(definition: &Value) -> bool {
    !named(definition).is_empty()
}

/// A renderer's output that's already there: a directory with `index.html` and `renderer.json`, or one HTML document
/// whose manifest is the package's own. Paths are relative to the package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Output {
    Directory(String),
    Document(String),
}

/// A command the team's own toolchain runs, in the package's directory, to build the renderer, and the directory it
/// writes, relative to the package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Build {
    pub command: Vec<String>,
    pub output: String,
}

impl Build {
    /// The command as a person would type it, for messages.
    pub fn display(&self) -> String {
        self.command.join(" ")
    }
}

/// A package's validated `renderer.json`.
#[derive(Clone, Debug, PartialEq)]
pub struct RendererSource {
    /// The manifest a host reads: the file without `output` and `build`, validated as a renderer manifest.
    pub manifest: Value,
    /// Where the output is: `output`, or `build.output` as a directory.
    pub output: Output,
    pub build: Option<Build>,
}

impl RendererSource {
    /// The output's path, relative to the package: the directory or document it reads.
    pub fn output_path(&self) -> &str {
        match &self.output {
            Output::Directory(path) | Output::Document(path) => path,
        }
    }

    /// The manifest's bytes, as a host reads `renderer.json`.
    pub fn manifest_bytes(&self) -> Vec<u8> {
        serde_json::to_vec_pretty(&self.manifest).unwrap_or_default()
    }
}

/// Parses a package's `renderer.json` bytes (see [`parse`]).
pub fn parse_bytes(bytes: &[u8]) -> Result<RendererSource> {
    ensure!(bytes.len() <= MAX_SOURCE_BYTES, "It is larger than {MAX_SOURCE_BYTES} bytes");
    let value: Value = serde_json::from_slice(bytes).context("It is not JSON")?;
    parse(&value)
}

/// Validates a package's `renderer.json` as the renderer SDK's `parseRendererSource` does: the manifest's fields, and
/// exactly one of `output` and `build`, whose paths stay inside the package.
pub fn parse(value: &Value) -> Result<RendererSource> {
    let object = value.as_object().context("It must be an object")?;
    let (output, build) = match (object.get("output"), object.get("build")) {
        (Some(output), None) => {
            let path = package_path(output, "output")?;
            let output = if is_document(&path) {
                Output::Document(path)
            } else {
                Output::Directory(path)
            };
            (output, None)
        }
        (None, Some(build)) => {
            let build = parse_build(build)?;
            (Output::Directory(build.output.clone()), Some(build))
        }
        _ => {
            bail!("It needs exactly one of output (output that's already there) and build ({{command, output}}, a command that builds it)")
        }
    };
    let rest: Map<String, Value> = object
        .iter()
        .filter(|(key, _)| !OUTPUT_FIELDS.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let manifest = renderer_manifest(&Value::Object(rest))?;
    Ok(RendererSource { manifest, output, build })
}

/// Whether an `output` names one HTML document rather than a directory.
fn is_document(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".html") || lower.ends_with(".htm")
}

fn parse_build(value: &Value) -> Result<Build> {
    ensure!(value.is_object(), "build must be {{command, output}}");
    fields(value, &["command", "output"], "build")?;
    let command = value["command"]
        .as_array()
        .filter(|command| !command.is_empty() && command.len() <= MAX_COMMAND_ARGUMENTS)
        .and_then(|command| {
            command
                .iter()
                .enumerate()
                .map(|(index, argument)| {
                    argument
                        .as_str()
                        .filter(|argument| !argument.contains('\0') && (index != 0 || !argument.is_empty()))
                        .map(str::to_owned)
                })
                .collect::<Option<Vec<_>>>()
        })
        .with_context(|| format!("build.command must be an argv of 1-{MAX_COMMAND_ARGUMENTS} strings, the first not empty"))?;
    Ok(Build {
        command,
        output: package_path(&value["output"], "build.output")?,
    })
}

/// A path relative to the package that stays inside it: no absolute or drive path, no `..`, no backslash.
fn package_path(value: &Value, field: &str) -> Result<String> {
    let inside = || format!("{field} must be a path inside the package, such as dist");
    let path = value.as_str().with_context(inside)?;
    let drive = path.as_bytes().get(1) == Some(&b':');
    ensure!(
        !path.is_empty()
            && path.chars().count() <= MAX_PATH
            && !path.starts_with('/')
            && !drive
            && !path.contains(['\\', '\0'])
            && path.split('/').all(|part| part != ".."),
        inside()
    );
    let normalized: Vec<&str> = path.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
    ensure!(!normalized.is_empty(), inside());
    Ok(normalized.join("/"))
}

/// The per-user cache directory a single-document renderer is laid out in as a bundle.
const DOCUMENTS_DIRECTORY: &str = "renderer-documents";

/// A single-document renderer (`output` naming an HTML file) laid out as a bundle, in the per-user cache: a directory,
/// named by the digest of its contents, holding the document as `index.html` and the manifest as `renderer.json`, for
/// what serves a bundle directory (saved documents, the renderer checks).
pub fn document_bundle(html: &[u8], manifest: &[u8]) -> Result<std::path::PathBuf> {
    use sha2::{Digest, Sha256};
    let mut digest = Sha256::new();
    digest.update((html.len() as u64).to_be_bytes());
    digest.update(html);
    digest.update(manifest);
    let parent = crate::cache::base()?.join(DOCUMENTS_DIRECTORY);
    let directory = parent.join(format!("{:x}", digest.finalize()));
    if directory.join("index.html").is_file() && directory.join("renderer.json").is_file() {
        return Ok(directory);
    }
    // Laid out beside it, then renamed into place: a reader never sees half of it, and two writers of the same
    // contents can't interleave.
    std::fs::create_dir_all(&parent)?;
    let staging = tempfile::Builder::new().prefix(".staging-").tempdir_in(&parent)?;
    std::fs::write(staging.path().join("index.html"), html)?;
    std::fs::write(staging.path().join("renderer.json"), manifest)?;
    if std::fs::rename(staging.path(), &directory).is_err() && !directory.join("renderer.json").is_file() {
        anyhow::bail!("Couldn't lay out the renderer's document in {}", directory.display());
    }
    Ok(directory)
}

/// The repository-relative path of `path` in `package`.
pub fn join(package: &str, path: &str) -> String {
    if package.is_empty() || package == "." {
        path.to_owned()
    } else {
        format!("{package}/{path}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn manifest() -> Value {
        json!({"format": "projections.renderer", "version": 0, "name": "flags", "title": "Flags", "handles": []})
    }

    fn with(fields: Value) -> Value {
        let mut value = manifest();
        for (key, field) in fields.as_object().unwrap() {
            value[key] = field.clone();
        }
        value
    }

    #[test]
    fn a_source_gives_its_manifest_and_where_its_output_is() {
        let built = parse(&with(json!({"build": {"command": ["npm", "run", "build"], "output": "./dist/"}}))).unwrap();
        assert_eq!(built.manifest, manifest());
        assert_eq!(built.output, Output::Directory("dist".into()));
        assert_eq!(built.build.as_ref().unwrap().display(), "npm run build");
        let committed = parse(&with(json!({"output": "out"}))).unwrap();
        assert_eq!((committed.output, committed.build), (Output::Directory("out".into()), None));
        let document = parse(&with(json!({"output": "index.HTML", "nests": ["graph"]}))).unwrap();
        assert_eq!(document.output, Output::Document("index.HTML".into()));
        assert_eq!(document.manifest["nests"], json!(["graph"]));
        // build.output is always a directory, whatever its name.
        let named = parse(&with(json!({"build": {"command": ["make"], "output": "out.html"}}))).unwrap();
        assert_eq!(named.output, Output::Directory("out.html".into()));
    }

    #[test]
    fn a_source_is_checked_strictly_naming_its_first_problem() {
        let cases = [
            (manifest(), "exactly one of output"),
            (
                with(json!({"output": "dist", "build": {"command": ["make"], "output": "dist"}})),
                "exactly one of output",
            ),
            (with(json!({"output": "../dist"})), "output must be a path inside the package"),
            (with(json!({"output": "/dist"})), "output must be a path inside the package"),
            (with(json!({"output": "C:dist"})), "output must be a path inside the package"),
            (with(json!({"output": "a\\b"})), "output must be a path inside the package"),
            (with(json!({"output": "."})), "output must be a path inside the package"),
            (
                with(json!({"build": {"command": [], "output": "dist"}})),
                "build.command must be an argv",
            ),
            (
                with(json!({"build": {"command": [""], "output": "dist"}})),
                "build.command must be an argv",
            ),
            (
                with(json!({"build": {"command": "npm run build", "output": "dist"}})),
                "build.command must be an argv",
            ),
            (
                with(json!({"build": {"command": ["make"]}})),
                "build.output must be a path inside the package",
            ),
            (
                with(json!({"build": {"command": ["make"], "output": "dist", "shell": true}})),
                "build",
            ),
            (with(json!({"output": "dist", "runtime": "sdk"})), "runtime"),
            (
                with(json!({"output": "dist", "name": "Not An Identifier"})),
                "name must be a lowercase identifier",
            ),
        ];
        for (value, expected) in cases {
            let error = format!("{:#}", parse(&value).unwrap_err());
            assert!(error.contains(expected), "{value}: {error}");
        }
        assert!(format!("{:#}", parse_bytes(b"not json").unwrap_err()).contains("not JSON"));
    }

    #[test]
    fn a_definition_names_its_renderer_by_package_or_bundle() {
        let package = json!({"renderer": {"source": "renderers/flags"}});
        assert_eq!(location(&package).unwrap(), Some(Location::Package("renderers/flags".into())));
        assert_eq!((named(&package), is_custom(&package)), ("renderers/flags", true));
        let bundle = json!({"renderer": {"bundle": "renderers/flags/dist"}});
        assert_eq!(location(&bundle).unwrap(), Some(Location::Bundle("renderers/flags/dist".into())));
        let builtin = json!({"renderer": "graph"});
        assert_eq!((location(&builtin).unwrap(), is_custom(&builtin)), (None, false));
        assert_eq!(join("renderers/flags", "dist"), "renderers/flags/dist");
        assert_eq!(join(".", "dist"), "dist");
    }
}
