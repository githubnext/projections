//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use crate::Mode;
use anyhow::{Result, bail};
use projections_extractor_sdk::{input, repository_path, text};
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
    let root = input(definition, "root", Some("."))?.to_owned();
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
        .transpose()?;
    let mode = match (input(definition, "manifest", Some("static"))?, imported) {
        ("static", None) => Mode::Static,
        ("static", Some(path)) => Mode::Imported(path.to_owned()),
        ("dump-package", None) => Mode::DumpPackage {
            swift: input(definition, "swiftPath", Some("swift"))?.to_owned(),
        },
        ("dump-package", Some(_)) => {
            bail!("`inputs.manifestJsonPath` imports dump-package output; it can't be combined with `inputs.manifest: \"dump-package\"`")
        }
        (other, _) => bail!("`inputs.manifest` must be \"static\" or \"dump-package\", not {other:?}"),
    };
    check_mode(&mode)?;
    Ok(mode)
}

/// The root package's directory `root` as a repository path (`""` for the repository's root), checked as
/// `inputs.root` is. The packages and pins stages read it so.
pub(crate) fn package_root(root: &str) -> Result<String> {
    repository_path(text(&json!(root), "inputs.root")?)
}

/// That `mode`'s file or program is what its input must be: a nonempty string without NULs. The packages stage checks
/// it so too.
pub(crate) fn check_mode(mode: &Mode) -> Result<()> {
    match mode {
        Mode::Static => Ok(()),
        Mode::Imported(path) => text(&json!(path), "inputs.manifestJsonPath").map(|_| ()),
        Mode::DumpPackage { swift } => text(&json!(swift), "inputs.swiftPath").map(|_| ()),
    }
}

/// Whether a definition with `inputs` requires `--trust`: only `swift package dump-package` runs anything, as it
/// compiles and runs the manifest.
pub fn requires_trust(inputs: &Value) -> bool {
    inputs.get("manifest").and_then(Value::as_str) == Some("dump-package")
}
