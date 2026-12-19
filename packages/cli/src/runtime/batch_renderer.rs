//! A projection's custom renderer, as the CI producer packages it in its batch (`show --all`, artifact version 3):
//! the renderer's output, read from the job's checkout, where the job's own build wrote it, it was committed, or, with
//! trust, its package's `build.command` builds it now; or why there is none. Only a self-contained output travels
//! for now: a bundle's or a directory output's `index.html`, or a single-document output.

use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::Runner;
use crate::{
    artifact,
    renderer_source::{self, Location, Output, SOURCE_FILE},
};

/// The largest self-contained renderer document an artifact carries, in bytes: `maxArtifactRendererDocumentBytes`.
const MAX_DOCUMENT_BYTES: usize = 8 * 1024 * 1024;
/// The largest notices beside it, in bytes: `maxArtifactNoticesBytes`.
const MAX_NOTICES_BYTES: usize = 2 * 1024 * 1024;
/// The diagnostic code of a renderer whose output the run has none of.
const UNAVAILABLE: &str = "RENDERER_OUTPUT_UNAVAILABLE";
/// The diagnostic code of a renderer whose output is invalid, or whose build failed.
const INVALID: &str = "RENDERER_INVALID";
/// The license notices a renderer's build writes beside its `index.html`.
const NOTICES_FILE: &str = "THIRD_PARTY_NOTICES.txt";

fn diagnostic(code: &str, message: String) -> Value {
    json!({"severity": "error", "code": code, "path": "", "message": message})
}

/// What the run has of a renderer: its files, or why it has none.
enum Packaged {
    Built {
        html: Vec<u8>,
        notices: Option<Vec<u8>>,
        manifest: Value,
    },
    Missing(Value),
}

impl Runner {
    /// The batch's `renderer` for `definition` (a projection's, normalized) at the commit `reference` the job checked
    /// out, or `None` for a built-in renderer.
    pub(super) fn batch_renderer(&self, definition: &Value, reference: &str) -> Option<Value> {
        let location = renderer_source::location(definition).ok()??;
        let path = if location.path().is_empty() { "." } else { location.path() };
        let mut entry = json!({"path": path});
        let inputs = self.renderer_inputs(definition, &location, reference);
        if let Ok(inputs) = &inputs {
            entry["inputs"] = json!(inputs);
        }
        let packaged = self
            .package_renderer(definition, &location)
            .unwrap_or_else(|error| Packaged::Missing(diagnostic(INVALID, format!("The renderer {path} is invalid: {error:#}"))));
        match packaged {
            Packaged::Built { html, notices, manifest } if inputs.is_ok() => {
                entry["status"] = json!("built");
                entry["document"] = json!(artifact::base64(&html));
                if let Some(notices) = notices {
                    entry["notices"] = json!(artifact::base64(&notices));
                }
                entry["manifest"] = manifest;
            }
            Packaged::Built { .. } => {
                let error = inputs.err().map(|error| format!("{error:#}")).unwrap_or_default();
                entry["status"] = json!("error");
                entry["diagnostics"] = json!([diagnostic(INVALID, format!("The renderer {path}'s sources can't be read: {error}"))]);
            }
            Packaged::Missing(diagnostic) => {
                entry["status"] = json!(if diagnostic["code"] == UNAVAILABLE {
                    "not-produced"
                } else {
                    "error"
                });
                entry["diagnostics"] = json!([diagnostic]);
            }
        }
        Some(entry)
    }

    /// The renderer's output in the job's checkout.
    fn package_renderer(&self, definition: &Value, location: &Location) -> Result<Packaged> {
        let root = self.repository_root()?;
        let (directory, single) = match location {
            Location::Bundle(bundle) => (bundle.clone(), None),
            Location::Package(package) => {
                let bytes = std::fs::read(root.join(renderer_source::join(package, SOURCE_FILE)))
                    .with_context(|| format!("The renderer package {package} has no {SOURCE_FILE}"))?;
                let source = renderer_source::parse_bytes(&bytes).with_context(|| format!("{package}/{SOURCE_FILE} is invalid"))?;
                let output = renderer_source::join(package, source.output_path());
                if let Some(build) = &source.build {
                    if !root.join(&output).join("index.html").is_file() && !self.trust {
                        return Ok(Packaged::Missing(diagnostic(
                            UNAVAILABLE,
                            format!(
                                "The renderer {package}'s output {output} isn't there: build it in the job before Projections runs (`{}`), or grant trust (`trust: true`) so the Action builds it",
                                build.display()
                            ),
                        )));
                    }
                    if self.trust
                        && let Err(error) = crate::renderer_builds::build_once(&root, definition)
                    {
                        return Ok(Packaged::Missing(diagnostic(
                            INVALID,
                            format!("The renderer {package} didn't build: {error}"),
                        )));
                    }
                }
                match source.output {
                    Output::Directory(_) => (output, None),
                    Output::Document(_) => (output, Some(source.manifest)),
                }
            }
        };
        if let Some(manifest) = single {
            let html =
                read_bounded(&root, &directory, MAX_DOCUMENT_BYTES)?.with_context(|| format!("Its output {directory} isn't there"))?;
            return Ok(Packaged::Built {
                html,
                notices: None,
                manifest,
            });
        }
        let Some(html) = read_bounded(&root, &renderer_source::join(&directory, "index.html"), MAX_DOCUMENT_BYTES)? else {
            return Ok(Packaged::Missing(diagnostic(
                UNAVAILABLE,
                format!("The renderer's output {directory} has no index.html: build it in the job before Projections runs"),
            )));
        };
        let manifest = read_bounded(&root, &renderer_source::join(&directory, "renderer.json"), MAX_DOCUMENT_BYTES)?
            .with_context(|| format!("{directory} has no renderer.json"))?;
        let manifest: Value = serde_json::from_slice(&manifest).with_context(|| format!("{directory}/renderer.json isn't JSON"))?;
        let manifest = crate::fixtures::renderer_manifest(&manifest).with_context(|| format!("{directory}/renderer.json is invalid"))?;
        let notices = read_bounded(&root, &renderer_source::join(&directory, NOTICES_FILE), MAX_NOTICES_BYTES)?;
        Ok(Packaged::Built { html, notices, manifest })
    }

    /// The SHA-256 of the renderer's sources at `reference`, as Git object IDs and paths: its declared `sources`, else
    /// its package (less the output its `build` writes) or its bundle. It changes only when they do.
    fn renderer_inputs(&self, definition: &Value, location: &Location, reference: &str) -> Result<String> {
        let root = self.repository_root()?;
        let declared: Vec<String> = definition["renderer"]["sources"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(crate::project::resolve)
            .collect::<Result<_>>()?;
        let excluded = match location {
            Location::Package(package) if declared.is_empty() => std::fs::read(root.join(renderer_source::join(package, SOURCE_FILE)))
                .ok()
                .and_then(|bytes| renderer_source::parse_bytes(&bytes).ok())
                .and_then(|source| source.build)
                .map(|build| renderer_source::join(package, &build.output)),
            _ => None,
        };
        let paths = if declared.is_empty() {
            vec![if location.path().is_empty() {
                ".".to_owned()
            } else {
                location.path().to_owned()
            }]
        } else {
            declared
        };
        ensure!(!reference.is_empty(), "No revision to read the renderer's sources at");
        let mut arguments = vec!["ls-tree", "-r", "--full-tree", reference, "--"];
        arguments.extend(paths.iter().map(String::as_str));
        let listed = self.git_text(&root, &arguments)?;
        let mut digest = Sha256::new();
        for line in listed.lines() {
            let Some((_, path)) = line.split_once('\t') else {
                bail!("Unexpected git ls-tree output");
            };
            if excluded
                .as_deref()
                .is_some_and(|output| path == output || path.starts_with(&format!("{output}/")))
            {
                continue;
            }
            digest.update(line.as_bytes());
            digest.update(b"\n");
        }
        Ok(format!("{:x}", digest.finalize()))
    }
}

/// The regular file `path` (repository-relative) in the checkout at `root`, at most `maximum` bytes; `None` when it isn't
/// there.
fn read_bounded(root: &std::path::Path, path: &str, maximum: usize) -> Result<Option<Vec<u8>>> {
    let file = root.join(path);
    let Ok(metadata) = std::fs::symlink_metadata(&file) else {
        return Ok(None);
    };
    ensure!(metadata.is_file(), "{path} isn't a regular file");
    ensure!(
        metadata.len() <= maximum as u64,
        "{path} is larger than {} MiB",
        maximum / (1024 * 1024)
    );
    let canonical = file.canonicalize()?;
    ensure!(canonical.starts_with(root.canonicalize()?), "{path} leaves the repository");
    Ok(Some(std::fs::read(canonical)?))
}
