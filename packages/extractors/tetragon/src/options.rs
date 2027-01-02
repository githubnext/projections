//! The built-in's inputs, read once from the definition ([`options`]) into the typed [`Options`] a composition is built
//! from: the only module that reads `inputs`, so each stage gets its part when it's created, never while it runs.

use anyhow::{Result, anyhow};
use projections_extractor_sdk::{Diagnostic, fail, globs, strings, text};
use serde_json::{Value, json};

/// `inputs.helm`: a chart rendered with the user's `helm template`, with trust. Each field as written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Helm {
    /// `inputs.helm.chart`: the chart's directory; `None` fails, as a definition that names none does.
    pub chart: Option<String>,
    /// `inputs.helm.helmPath`, default `helm`.
    pub helm_path: Option<String>,
    /// `inputs.helm.releaseName`, default `release`.
    pub release_name: Option<String>,
    /// `inputs.helm.namespace`.
    pub namespace: Option<String>,
    /// `inputs.helm.values`: the values files, those the revision has passed to `helm template`.
    pub values: Vec<String>,
}

/// `inputs.kustomize`: a kustomization rendered with the user's `kustomize build`, with trust. Each field as written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kustomize {
    /// `inputs.kustomize.path`: the kustomization's directory; `None` fails, as a definition that names none does.
    pub path: Option<String>,
    /// `inputs.kustomize.kustomizePath`, default `kustomize`.
    pub kustomize_path: Option<String>,
}

/// The manifests to read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sources {
    /// `inputs.renderedManifestsPath`: one already rendered file; nothing else is read.
    Rendered(String),
    /// Those a chart and a kustomization render, and the files `paths` (else [`crate::DEFAULT_PATHS`], unless a
    /// chart or kustomization is set) selects but `exclude` leaves out.
    Selected {
        helm: Option<Helm>,
        kustomize: Option<Kustomize>,
        /// `inputs.paths` as written, at least one glob.
        paths: Option<Vec<String>>,
        /// `inputs.exclude` as written.
        exclude: Vec<String>,
    },
}

impl Default for Sources {
    fn default() -> Self {
        Sources::Selected {
            helm: None,
            kustomize: None,
            paths: None,
            exclude: vec![],
        }
    }
}

/// The built-in's inputs: the sources stage takes the sources, the CRDs stage the CRD files, the policies and workloads
/// stages the namespace, the agent and kernels stages their files and the workloads stage its globs
/// ([`crate::sources_stage`], [`crate::crds`], [`crate::policies`], [`crate::agent_stage`], [`crate::kernels_stage`],
/// [`crate::workloads_stage`]). The default reads [`crate::DEFAULT_PATHS`] and no deployment facts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// `inputs.namespace`: the namespace a namespaced policy without one is in.
    pub namespace: Option<String>,
    pub sources: Sources,
    /// `inputs.crdPath` (a single file as a list of one), as written: the CRD files policies are checked against.
    pub crd_paths: Option<Vec<String>>,
    /// `inputs.agentValuesPath`: the Tetragon agent's Helm values.
    pub agent_values_path: Option<String>,
    /// `inputs.kernelProfilesPath`: the kernel profiles.
    pub kernel_profiles_path: Option<String>,
    /// `inputs.workloadPaths` as written: the globs of the workload manifests.
    pub workload_paths: Option<Vec<String>>,
}

/// The built-in's inputs, read from the definition, failing as the built-in does on an invalid one: the namespace, the
/// sources (an already rendered file, else a chart, a kustomization, the paths and the exclusions), the CRD files, the
/// agent's values, the kernel profiles, then the workload globs.
pub fn options(definition: &Value) -> Result<Options> {
    let inputs = &definition["inputs"];
    let given = |name: &str| inputs.get(name).filter(|value| !value.is_null());
    let file = |name: &str| -> Result<Option<String>> {
        let label = format!("inputs.{name}");
        given(name)
            .map(|value| text(value, &label).map(str::to_owned))
            .transpose()
            .map_err(|error| invalid(&label, &error))
    };
    let namespace = file("namespace")?;
    let sources = match given("renderedManifestsPath") {
        Some(_) => Sources::Rendered(file("renderedManifestsPath")?.unwrap_or_default()),
        None => selected(inputs)?,
    };
    let crd_paths = match given("crdPath") {
        None => None,
        Some(Value::String(path)) => Some(vec![path.clone()]),
        Some(paths) => Some(strings(paths, "inputs.crdPath").map_err(|error| invalid("inputs.crdPath", &error))?),
    };
    let options = Options {
        namespace,
        sources,
        crd_paths,
        agent_values_path: file("agentValuesPath")?,
        kernel_profiles_path: file("kernelProfilesPath")?,
        workload_paths: given("workloadPaths").map(workload_paths).transpose()?,
    };
    check(&options)?;
    Ok(options)
}

/// The sources `inputs` select without a rendered file: a chart, a kustomization, the paths and the exclusions.
fn selected(inputs: &Value) -> Result<Sources> {
    let given = |name: &str| inputs.get(name).filter(|value| !value.is_null());
    let field = |object: &Value, name: &str, label: &str| -> Result<Option<String>> {
        let label = format!("{label}.{name}");
        object
            .get(name)
            .filter(|value| !value.is_null())
            .map(|value| text(value, &label).map(str::to_owned))
            .transpose()
            .map_err(|error| invalid(&label, &error))
    };
    let helm = match given("helm") {
        Some(helm) => Some(Helm {
            chart: Some(field(helm, "chart", "inputs.helm")?.ok_or_else(|| required("inputs.helm.chart"))?),
            helm_path: field(helm, "helmPath", "inputs.helm")?,
            release_name: field(helm, "releaseName", "inputs.helm")?,
            namespace: field(helm, "namespace", "inputs.helm")?,
            values: helm
                .get("values")
                .filter(|values| !values.is_null())
                .map(|values| strings(values, "inputs.helm.values"))
                .transpose()
                .map_err(|error| invalid("inputs.helm.values", &error))?
                .unwrap_or_default(),
        }),
        None => None,
    };
    let kustomize = match given("kustomize") {
        Some(kustomize) => Some(Kustomize {
            path: Some(field(kustomize, "path", "inputs.kustomize")?.ok_or_else(|| required("inputs.kustomize.path"))?),
            kustomize_path: field(kustomize, "kustomizePath", "inputs.kustomize")?,
        }),
        None => None,
    };
    let paths = match given("paths") {
        Some(paths) => {
            if paths.as_array().is_some_and(Vec::is_empty) {
                return Err(no_paths());
            }
            Some(strings(paths, "inputs.paths").map_err(|error| invalid("inputs.paths", &error))?)
        }
        None => None,
    };
    let exclude = given("exclude");
    let exclude = globs(exclude, "inputs.exclude")
        .and_then(|_| exclude.map_or(Ok(vec![]), |exclude| strings(exclude, "inputs.exclude")))
        .map_err(|error| invalid("inputs.exclude", &error))?;
    Ok(Sources::Selected {
        helm,
        kustomize,
        paths,
        exclude,
    })
}

/// That `options` are what their inputs must be ([`check_sources`], each path, glob and name a nonempty string
/// without NULs). Each stage checks its part so too.
pub(crate) fn check(options: &Options) -> Result<()> {
    if let Some(namespace) = &options.namespace {
        nonempty(namespace, "inputs.namespace")?;
    }
    check_sources(&options.sources)?;
    if let Some(paths) = &options.crd_paths {
        entries(paths, "inputs.crdPath")?;
    }
    if let Some(path) = &options.agent_values_path {
        nonempty(path, "inputs.agentValuesPath")?;
    }
    if let Some(path) = &options.kernel_profiles_path {
        nonempty(path, "inputs.kernelProfilesPath")?;
    }
    if let Some(paths) = &options.workload_paths {
        entries(paths, "inputs.workloadPaths")?;
    }
    Ok(())
}

/// That `sources` are what their inputs must be: a chart and a kustomization each with its directory, the paths at
/// least one glob, and each path, glob and name a nonempty string without NULs. The sources stage and
/// [`crate::sources`] check them so too, before anything runs.
pub(crate) fn check_sources(sources: &Sources) -> Result<()> {
    let (helm, kustomize, paths, exclude) = match sources {
        Sources::Rendered(path) => return nonempty(path, "inputs.renderedManifestsPath"),
        Sources::Selected {
            helm,
            kustomize,
            paths,
            exclude,
        } => (helm, kustomize, paths, exclude),
    };
    let optional = |value: &Option<String>, label: &str| value.as_deref().map_or(Ok(()), |value| nonempty(value, label));
    if let Some(helm) = helm {
        nonempty(
            helm.chart.as_deref().ok_or_else(|| required("inputs.helm.chart"))?,
            "inputs.helm.chart",
        )?;
        optional(&helm.helm_path, "inputs.helm.helmPath")?;
        optional(&helm.release_name, "inputs.helm.releaseName")?;
        optional(&helm.namespace, "inputs.helm.namespace")?;
        entries(&helm.values, "inputs.helm.values")?;
    }
    if let Some(kustomize) = kustomize {
        nonempty(
            kustomize.path.as_deref().ok_or_else(|| required("inputs.kustomize.path"))?,
            "inputs.kustomize.path",
        )?;
        optional(&kustomize.kustomize_path, "inputs.kustomize.kustomizePath")?;
    }
    if let Some(paths) = paths {
        if paths.is_empty() {
            return Err(no_paths());
        }
        entries(paths, "inputs.paths")?;
    }
    globs(Some(&json!(exclude)), "inputs.exclude").map_err(|error| invalid("inputs.exclude", &error))?;
    Ok(())
}

/// `value`, the workload globs, as `inputs.workloadPaths` must be: a list of nonempty strings without NULs, else the
/// failure an invalid one reports. [`crate::workloads`] checks its globs so too.
pub(crate) fn workload_paths(value: &Value) -> Result<Vec<String>> {
    let paths = strings(value, "inputs.workloadPaths").map_err(|error| invalid("inputs.workloadPaths", &error))?;
    entries(&paths, "inputs.workloadPaths")?;
    Ok(paths)
}

/// That each of `values` is a nonempty string without NULs, with `/` as its only separator, as an entry of the input
/// `label` (a path or glob the definition declares) must be.
pub(crate) fn entries(values: &[String], label: &str) -> Result<()> {
    for value in values {
        nonempty(value, label)?;
        projections_extractor_sdk::declared(value).map_err(|error| invalid(label, &error))?;
    }
    Ok(())
}

/// That `value` is what the input `label` must be: a nonempty string without NULs.
pub(crate) fn nonempty(value: &str, label: &str) -> Result<()> {
    text(&json!(value), label).map(|_| ()).map_err(|error| invalid(label, &error))
}

/// The failure of an `inputs.paths` that names no glob.
fn no_paths() -> anyhow::Error {
    invalid("inputs.paths", &anyhow!("inputs.paths must name at least one glob"))
}

/// The failure of a definition without the input `label`, which the input around it requires.
pub(crate) fn required(label: &str) -> anyhow::Error {
    invalid(label, &anyhow!("{label} is required"))
}

/// The failure of the input `label` that isn't what it must be, for `error`.
pub(crate) fn invalid(label: &str, error: &anyhow::Error) -> anyhow::Error {
    let summary = match label {
        "inputs.namespace" => "inputs.namespace isn't a namespace: set it to the namespace of the policies and workloads that name none",
        "inputs.renderedManifestsPath" => {
            "inputs.renderedManifestsPath isn't a file's path: set it to the rendered manifests' path, relative to the repository's root"
        }
        "inputs.crdPath" => "inputs.crdPath isn't a file's path or a list of them: set it to the policy CRDs' files",
        "inputs.agentValuesPath" => "inputs.agentValuesPath isn't a file's path: set it to the Tetragon agent's Helm values file",
        "inputs.kernelProfilesPath" => "inputs.kernelProfilesPath isn't a file's path: set it to the kernel profiles' file",
        "inputs.workloadPaths" => "inputs.workloadPaths isn't a list of globs: set it to the globs of the workload manifests",
        "inputs.paths" => "inputs.paths isn't a list of globs: set it to the globs of the policy files, at least one",
        "inputs.exclude" => "inputs.exclude isn't a list of globs: set it to the globs of the files to leave out",
        "inputs.helm.chart" => "inputs.helm.chart isn't set: set it to the chart's directory, relative to the repository's root",
        "inputs.helm.values" => "inputs.helm.values isn't a list of files: set it to the chart's values files",
        "inputs.kustomize.path" => {
            "inputs.kustomize.path isn't set: set it to the kustomization's directory, relative to the repository's root"
        }
        "inputs.helm.helmPath" => "inputs.helm.helmPath isn't a program: set it to Helm's executable, or leave it out",
        "inputs.helm.releaseName" => "inputs.helm.releaseName isn't a release's name: set it, or leave it out",
        "inputs.helm.namespace" => "inputs.helm.namespace isn't a namespace: set it, or leave it out",
        "inputs.kustomize.kustomizePath" => {
            "inputs.kustomize.kustomizePath isn't a program: set it to Kustomize's executable, or leave it out"
        }
        _ => "An input isn't what it must be: fix the one the first error names",
    };
    fail(summary, Some(Diagnostic::new(format!("{error:#}"))))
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
