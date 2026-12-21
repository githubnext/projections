//! The manifests to read: rendered by helm or kustomize, an already rendered
//! file, or the repository's YAML files that mention `TracingPolicy`.

use crate::failure::{failing, not_started};
use crate::options::{Helm, Kustomize, Sources, check_sources, entries, invalid};
use anyhow::{Context as _, Result};
use projections_extractor_sdk::{Context, globs, path, read_source};
use serde_json::{Value, json};
use std::path::Path;

/// The globs read without `inputs.paths`.
pub const DEFAULT_PATHS: &[&str] = &["**/*.yaml", "**/*.yml"];

/// One file of manifests.
pub struct Source {
    /// The file's path, or the command that rendered it (`helm template deploy/tetragon`).
    pub label: String,
    /// Its manifests' YAML.
    pub text: String,
    /// Selected by a glob, so it may be a file of another kind that only mentions policies.
    pub globbed: bool,
}

/// Renders a chart and a kustomization with the user's own tools, without a shell.
fn rendered(root: &Path, helm: Option<&Helm>, kustomize: Option<&Kustomize>, cx: &Context) -> Result<Vec<Source>> {
    let mut sources = vec![];
    let inside = |relative: &str| -> Result<String> {
        path(root, relative, false, false)?;
        Ok(relative.to_owned())
    };
    if let Some(helm) = helm {
        trusted(cx)?;
        let chart = helm.chart.as_deref().context("inputs.helm.chart is required")?;
        // A revision without the chart (before it was added) renders nothing from it.
        if cx.subject_exists(chart).map_err(|error| outside("inputs.helm.chart", error))? {
            sources.push(helm_template(cx, root, helm, chart, &inside)?);
        }
    }
    if let Some(kustomize) = kustomize {
        trusted(cx)?;
        let directory = kustomize.path.as_deref().context("inputs.kustomize.path is required")?;
        if cx
            .subject_exists(directory)
            .map_err(|error| outside("inputs.kustomize.path", error))?
        {
            let directory = inside(directory).map_err(|error| outside("inputs.kustomize.path", error))?;
            let text = cx
                .tool(kustomize.kustomize_path.as_deref().unwrap_or("kustomize"))
                .args(["build", directory.as_str()])
                .dir(root)
                .purpose("Rendering the kustomization's manifests")
                .run()
                .map_err(|error| {
                    let summary = if not_started(&error) {
                        "Kustomize couldn't start: install it, or set inputs.kustomize.kustomizePath to its executable"
                    } else {
                        "kustomize build couldn't render the kustomization: fix what the first error says"
                    };
                    failing(summary, None, error)
                })?
                .stdout;
            sources.push(Source {
                label: format!("kustomize build {directory}"),
                text,
                globbed: false,
            });
        }
    }
    Ok(sources)
}

type Inside<'a> = dyn Fn(&str) -> Result<String> + 'a;

/// Fails unless the invocation trusts the repository, as rendering with the user's tools needs.
fn trusted(cx: &Context) -> Result<()> {
    cx.require_trust().map_err(|error| {
        failing(
            "Rendering the chart or kustomization needs trust: review the projection, then pass --trust",
            None,
            error,
        )
    })
}

/// The failure of the input `label`, a path, outside the project, for `error`.
fn outside(label: &str, error: anyhow::Error) -> anyhow::Error {
    failing(
        &format!("{label} isn't within the project: set it relative to the project's root"),
        None,
        error,
    )
}

/// `helm template` of the chart, with the values files the revision has.
fn helm_template(cx: &Context, root: &Path, helm: &Helm, chart: &str, inside: &Inside<'_>) -> Result<Source> {
    let chart = inside(chart).map_err(|error| outside("inputs.helm.chart", error))?;
    let mut argv = vec![
        "template".to_owned(),
        helm.release_name.clone().unwrap_or_else(|| "release".into()),
        chart.clone(),
        "--skip-tests".into(),
    ];
    if let Some(namespace) = &helm.namespace {
        argv.extend(["--namespace".into(), namespace.clone()]);
    }
    for file in &helm.values {
        if cx.input_exists(file)? {
            argv.extend([
                "--values".into(),
                inside(file).map_err(|error| outside("inputs.helm.values", error))?,
            ]);
        }
    }
    let text = cx
        .tool(helm.helm_path.as_deref().unwrap_or("helm"))
        .args(argv)
        .dir(root)
        .purpose("Rendering the chart's manifests")
        .run()
        .map_err(|error| {
            let summary = if not_started(&error) {
                "Helm couldn't start: install it, or set inputs.helm.helmPath to its executable"
            } else {
                "helm template couldn't render the chart: fix what the first error says"
            };
            failing(summary, None, error)
        })?
        .stdout;
    Ok(Source {
        label: format!("helm template {chart}"),
        text,
        globbed: false,
    })
}

/// The declared globs `patterns` (each checked as an entry of the input `label` is) that match some file of the
/// revision. One that matches none (the revision predates what it selects) is recorded as missing; when they select
/// the policies themselves (`subject`), they are the anchors of the extraction's subject
/// ([`Context::subject_matches`]).
pub fn matching(cx: &Context, files: &[String], patterns: &[String], label: &str, subject: bool) -> Result<Value> {
    entries(patterns, label)?;
    let mut present = vec![];
    for pattern in patterns {
        let matches = if subject {
            cx.subject_matches(pattern, files)?
        } else {
            let glob = projections_extractor_sdk::glob(pattern).map_err(|error| invalid(label, &error))?;
            let matches = files.iter().any(|file| glob.is_match(file));
            if !matches {
                cx.missing_input(pattern);
            }
            matches
        };
        if matches {
            present.push(pattern.clone());
        }
    }
    Ok(json!(present))
}

/// The manifests to read, and whether the policy set is present: whether any of
/// what selects it (rendered manifests, a chart, a kustomization, `paths` or the
/// default globs) exists at the revision.
pub fn sources(root: &Path, files: &[String], selection: &Sources, cx: &Context) -> Result<(Vec<Source>, bool)> {
    check_sources(selection)?;
    let (helm, kustomize, paths, exclude) = match selection {
        Sources::Rendered(path) => {
            if !cx
                .subject_exists(path)
                .map_err(|error| outside("inputs.renderedManifestsPath", error))?
            {
                return Ok((vec![], false));
            }
            let text = read_source(root, path).map_err(|error| {
                failing(
                    "The rendered manifests can't be read: check that inputs.renderedManifestsPath names a text file",
                    Some(path),
                    error,
                )
            })?;
            let source = Source {
                label: path.to_owned(),
                text,
                globbed: false,
            };
            return Ok((vec![source], true));
        }
        Sources::Selected {
            helm,
            kustomize,
            paths,
            exclude,
        } => (helm, kustomize, paths, exclude),
    };
    let renders = helm.is_some() || kustomize.is_some();
    let mut sources = rendered(root, helm.as_ref(), kustomize.as_ref(), cx)?;
    let rendered = !sources.is_empty();
    let explicit = paths
        .as_deref()
        .map(|paths| matching(cx, files, paths, "inputs.paths", true))
        .transpose()?;
    // With a chart or kustomization, files are read only when `paths` selects them.
    if renders && explicit.is_none() {
        return Ok((sources, rendered));
    }
    // Every declared glob matches nothing: the revision has none of the policies yet.
    if explicit.as_ref().is_some_and(|paths| paths == &json!([])) {
        return Ok((sources, rendered));
    }
    let explicit = explicit.as_ref();
    let (include, globbed) = match explicit {
        Some(paths) => (
            globs(Some(paths), "inputs.paths").map_err(|error| invalid("inputs.paths", &error))?,
            true,
        ),
        None => (
            globs(Some(&json!(DEFAULT_PATHS)), "paths")?,
            cx.subject_matches_any(DEFAULT_PATHS, files)?,
        ),
    };
    let exclude = globs(Some(&json!(exclude)), "inputs.exclude").map_err(|error| invalid("inputs.exclude", &error))?;
    let mut matched: Vec<&String> = files
        .iter()
        .filter(|file| include.iter().any(|glob| glob.is_match(file)))
        .filter(|file| !exclude.iter().any(|glob| glob.is_match(file)))
        .collect();
    matched.sort();
    for file in matched {
        let text = read_source(root, file).map_err(|error| {
            failing(
                "A policy file can't be read: check that it's a text file, or leave it out with inputs.exclude",
                Some(file),
                error,
            )
        })?;
        if text.contains("TracingPolicy") {
            sources.push(Source {
                label: file.clone(),
                text,
                globbed: true,
            });
        }
    }
    Ok((sources, rendered || globbed))
}
