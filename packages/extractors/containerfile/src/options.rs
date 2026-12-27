//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::Result;
use projections_extractor_sdk::{Diagnostic, fail, strings};
use serde_json::Value;

/// The built-in's inputs. The default reads every file [`crate::DEFAULT_PATHS`] matches, approves every registry and
/// looks up no manifest.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.paths`: the globs selecting the Containerfiles to read, at least one; `None` reads
    /// [`crate::DEFAULT_PATHS`].
    pub paths: Option<Vec<String>>,
    /// `inputs.exclude`: the globs of files to skip.
    pub exclude: Vec<String>,
    /// `inputs.approvedRegistries`: the registries base images may come from (`registry.example.com`, `docker.io` for
    /// images that name none). Empty approves every one, and marks none.
    pub approved_registries: Vec<String>,
    /// `inputs.manifestsPath`: the folder of the revision holding the manifests of digest-pinned base images, each as
    /// `sha256/<hex>` with its exact bytes, as an OCI image layout's `blobs` folder does; `None` looks none up.
    /// Reading them runs nothing.
    pub manifests_path: Option<String>,
}

const MANIFESTS_PATH: &str = "inputs.manifestsPath isn't a folder of the revision: set it to the relative path of the folder that holds the saved manifests, such as .container-manifests";

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let given = |name: &str| inputs.get(name).filter(|value| !value.is_null());
    let list = |name: &str, summary: &str| -> Result<Option<Vec<String>>> {
        given(name)
            .map(|value| strings(value, &format!("inputs.{name}")))
            .transpose()
            .map_err(|error| invalid(summary, &error))
    };
    let paths = list(
        "paths",
        "inputs.paths isn't a list of globs: set it to the globs of the Containerfiles to read, such as docker/**/Dockerfile",
    )?;
    if paths.as_ref().is_some_and(Vec::is_empty) {
        return Err(invalid(
            "inputs.paths isn't a list of globs: set it to the globs of the Containerfiles to read, such as docker/**/Dockerfile",
            &anyhow::anyhow!("inputs.paths must name at least one glob"),
        ));
    }
    let exclude = list(
        "exclude",
        "inputs.exclude isn't a list of globs: set it to the globs of the files to leave out",
    )?;
    let approved_registries = list(
        "approvedRegistries",
        "inputs.approvedRegistries isn't a list of registries: set it to registry hosts, such as registry.example.com",
    )?;
    let manifests_path = given("manifestsPath")
        .map(|value| match value.as_str().and_then(folder) {
            Some(folder) => Ok(folder),
            None => Err(invalid(
                MANIFESTS_PATH,
                &anyhow::anyhow!("inputs.manifestsPath must be a relative path inside the revision, without `..`"),
            )),
        })
        .transpose()?;
    Ok(Options {
        paths,
        exclude: exclude.unwrap_or_default(),
        approved_registries: approved_registries.unwrap_or_default(),
        manifests_path,
    })
}

/// `path` as a folder of the revision (`a/b`, without a trailing slash; `.` for the project itself), if it is one: a
/// relative path with no `..`, no backslash and nothing a glob would read.
fn folder(path: &str) -> Option<String> {
    let trimmed = path.trim_end_matches('/');
    let plain = !trimmed.is_empty()
        && !trimmed.starts_with('/')
        && !trimmed.contains(['\\', ':', '*', '?', '[', ']', '{', '}', '\0'])
        && trimmed.split('/').all(|part| !part.is_empty() && part != "..");
    plain.then(|| {
        let parts: Vec<&str> = trimmed.split('/').filter(|part| *part != ".").collect();
        if parts.is_empty() { ".".to_owned() } else { parts.join("/") }
    })
}

/// The failure of an input that isn't what it must be, for `summary` and `error`.
pub(crate) fn invalid(summary: &str, error: &anyhow::Error) -> anyhow::Error {
    fail(summary, Some(Diagnostic::new(format!("{error:#}"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manifests_folder_stays_inside_the_revision() {
        assert_eq!(folder("manifests/"), Some("manifests".into()));
        assert_eq!(folder("./ci/manifests"), Some("ci/manifests".into()));
        assert_eq!(folder("."), Some(".".into()));
        for outside in ["", "/etc", "../x", "a/../../b", "a\\b", "C:/x", "a//b", "m/*"] {
            assert_eq!(folder(outside), None, "{outside}");
        }
    }
}
