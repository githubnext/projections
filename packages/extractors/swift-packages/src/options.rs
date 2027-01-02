//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::Mode;
use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, input, repository_path, text};
use serde_json::{Value, json};

/// The built-in's inputs: the packages stage takes the root and the mode, the pins stage the root
/// ([`crate::packages`], [`crate::pins`]). The default reads the package at the repository's root without running its
/// manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// `inputs.root` as written: the root package's directory, relative to the repository; `"."` for its root.
    pub root: String,
    /// How the manifests are read ([`mode`]).
    pub mode: Mode,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            root: ".".to_owned(),
            mode: Mode::Static,
        }
    }
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    let root = input(definition, "root", Some("."))
        .map_err(|error| invalid_root(&error))?
        .to_owned();
    package_root(&root)?;
    Ok(Options {
        root,
        mode: mode(definition)?,
    })
}

/// How the definition's inputs read the manifests: `inputs.manifest` (`static`, the default, or `dump-package`), or
/// `inputs.manifestJsonPath` to import dump-package output, which `dump-package` can't be combined with.
/// `inputs.swiftPath` is read only for `dump-package`.
pub fn mode(definition: &Value) -> Result<Mode> {
    let inputs = &definition["inputs"];
    let imported = inputs
        .get("manifestJsonPath")
        .map(|_| input(definition, "manifestJsonPath", None))
        .transpose()
        .map_err(|error| invalid_manifest_json_path(&error))?;
    let manifest = input(definition, "manifest", Some("static")).map_err(|error| invalid_manifest(format!("{error:#}")))?;
    let mode = match (manifest, imported) {
        ("static", None) => Mode::Static,
        ("static", Some(path)) => Mode::Imported(path.to_owned()),
        ("dump-package", None) => Mode::DumpPackage {
            swift: input(definition, "swiftPath", Some("swift"))
                .map_err(|error| invalid_swift_path(&error))?
                .to_owned(),
        },
        ("dump-package", Some(_)) => {
            return Err(fail(
                "inputs.manifestJsonPath can't be combined with inputs.manifest set to dump-package: leave one of them out",
                Some(Diagnostic::new(
                    "`inputs.manifestJsonPath` imports dump-package output; it can't be combined with `inputs.manifest: \"dump-package\"`",
                )),
            ));
        }
        (other, _) => {
            return Err(invalid_manifest(format!(
                "`inputs.manifest` must be \"static\" or \"dump-package\", not {other:?}"
            )));
        }
    };
    check_mode(&mode)?;
    Ok(mode)
}

/// The root package's directory `root` as a repository path (`""` for the repository's root), checked as
/// `inputs.root` is. The packages and pins stages read it so.
pub(crate) fn package_root(root: &str) -> Result<String> {
    text(&json!(root), "inputs.root")
        .and_then(repository_path)
        .map_err(|error| invalid_root(&error))
}

/// The failure of an `inputs.root` that doesn't name a directory in the repository, for `error`.
fn invalid_root(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.root isn't a directory in the repository: set it to the package's directory, relative to the repository's root",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The failure of an `inputs.manifest` that isn't a way to read the manifests, for `detail`.
fn invalid_manifest(detail: String) -> anyhow::Error {
    fail(
        "inputs.manifest isn't a way this extractor reads manifests: set it to static or dump-package",
        Some(Diagnostic::new(detail)),
    )
}

/// The failure of an `inputs.manifestJsonPath` that isn't a path, for `error`.
fn invalid_manifest_json_path(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.manifestJsonPath isn't a path: set it to the file holding swift package dump-package output, or leave it out",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// The failure of an `inputs.swiftPath` that isn't a program, for `error`.
fn invalid_swift_path(error: &anyhow::Error) -> anyhow::Error {
    fail(
        "inputs.swiftPath isn't a program: set it to the Swift executable, or leave it out to run swift",
        Some(Diagnostic::new(format!("{error:#}"))),
    )
}

/// That `mode`'s file or program is what its input must be: a nonempty string without NULs. The packages stage checks
/// it so too.
pub(crate) fn check_mode(mode: &Mode) -> Result<()> {
    match mode {
        Mode::Static => Ok(()),
        Mode::Imported(path) if rooted(path) => Err(invalid_manifest_json_path(&anyhow::anyhow!(
            "inputs.manifestJsonPath names a file relative to the project, not {path}"
        ))),
        Mode::Imported(path) => text(&json!(path), "inputs.manifestJsonPath")
            .map(|_| ())
            .map_err(|error| invalid_manifest_json_path(&error)),
        Mode::DumpPackage { swift } => text(&json!(swift), "inputs.swiftPath")
            .map(|_| ())
            .map_err(|error| invalid_swift_path(&error)),
    }
}

/// Whether a definition with `inputs` requires `--trust`: only `swift package dump-package` runs anything, as it
/// compiles and runs the manifest.
pub fn requires_trust(inputs: &Value) -> bool {
    inputs.get("manifest").and_then(Value::as_str) == Some("dump-package")
}

/// The definition's inputs as a Starlark script's `pipeline(options, inputs)` receives them (experimental): all of them,
/// the built-in's own and any the script reads for its own settings, untouched.
#[cfg(feature = "scripts")]
pub(crate) fn script_inputs(definition: &Value) -> Value {
    match &definition["inputs"] {
        Value::Null => serde_json::json!({}),
        inputs => inputs.clone(),
    }
}

/// The [`Options`] a script's stage factory is given, read and checked as the inputs of the same names are, so a
/// factory fails as the definition would: a `None` is left unset.
#[cfg(feature = "scripts")]
pub(crate) fn stage_options(given: &Value) -> Result<Options> {
    let inputs: serde_json::Map<String, Value> = given
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, value)| !value.is_null())
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    options(&serde_json::json!({ "inputs": inputs }))
}

/// Whether `path` starts at a root (`/tmp/x`), or on Windows a share (`\\share\x`) or holds a `:` in any segment (a
/// drive, `C:\x` or `src/D:cache`), so it can't be relative to the project: as the SDK's paths read it, where `:` and
/// `\` are a file name's own elsewhere.
fn rooted(path: &str) -> bool {
    path.starts_with('/') || (cfg!(windows) && (path.starts_with('\\') || path.contains(':')))
}
