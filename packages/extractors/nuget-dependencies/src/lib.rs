//! Resolved NuGet `project.assets.json` graph: imported from the revision, or
//! restored for it with the repository's own `dotnet`.

use anyhow::{Context as _, Result, bail, ensure};
use paths::{joined, labels, located, normalized, unrooted};
use projections_extractor_dotnet_support::Dotnet;
use projections_extractor_sdk::{
    Context, Descriptor, Scratch, Trust, array, extraction, key, object, path, read_json, relationship, strings, text, unique_relationships,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

mod paths;

pub const ID: &str = "nuget-dependencies";

/// One project's assets.
struct Project {
    /// The project file's path, relative to the project Projections examines: what identifies it, since several
    /// projects can share a name (the same `AssemblyName` or file name in different directories).
    path: String,
    /// The project file its project references are relative to: its path, unless several imported assets files
    /// are that project's, which are then identified by theirs.
    file: String,
    /// Where the assets came from, for errors: the assets file read, or the project restored.
    source: String,
    assets: Value,
}

/// The project files a restore covers by default: every one in the revision.
const PROJECT_EXTENSIONS: [&str; 3] = [".csproj", ".fsproj", ".vbproj"];

/// The .NET SDK errors that say a project needs a workload (MAUI, Android, iOS
/// and the like) this installation lacks: NETSDK1147 names the missing workloads,
/// NETSDK1139 a target platform no installed workload provides.
const MISSING_WORKLOAD: [&str; 2] = ["NETSDK1147", "NETSDK1139"];

/// Lets a Windows-only project (a `net8.0-windows` target, `UseWPF` or `UseWindowsForms`)
/// restore on Linux and macOS, where the SDK otherwise refuses it with [`WINDOWS_ONLY`].
/// Only such a project is restored with it: it also makes every project download the
/// Windows targeting packs, which an offline cache or a private feed may not have.
const WINDOWS_TARGETING: &str = "-p:EnableWindowsTargeting=true";

/// The .NET SDK error that says a project targets Windows, which this operating
/// system can't restore without [`WINDOWS_TARGETING`].
const WINDOWS_ONLY: &str = "NETSDK1100";

/// The NuGet errors that say a package feed couldn't be reached or refused
/// access: NU1301 (a source's service index can't be loaded) and NU1801 (the
/// same as a warning, an error under TreatWarningsAsErrors).
const UNREACHABLE_FEED: [&str; 2] = ["NU1301", "NU1801"];

/// HTTP statuses a feed refuses access with, as NuGet reports them.
const REFUSED: [&str; 3] = ["401 (Unauthorized)", "403 (Forbidden)", "407 (Proxy Authentication Required)"];

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "NuGet dependencies",
        description: "Resolved NuGet project.assets.json graph",
        schema: "graph/v0",
        renderer: "dependencies",
        trust: Trust::WhenExecutingTools,
        access: projections_extractor_sdk::Access::Checkout,
        determinism: projections_extractor_sdk::Determinism::Environmental,
        inputs: json!({
            "assetsPaths":"Explicit array of restored obj/project.assets.json paths, part of each revision; otherwise each revision is restored",
            "projects":"Array of project files to restore; default every .csproj, .fsproj and .vbproj",
            "dotnet":"The dotnet executable that restores; default dotnet"
        }),
        template_inputs: None,
        template_execution: Some(json!({"environment": ["HOME", "USERPROFILE", "DOTNET_ROOT", "NUGET_PACKAGES"]})),
        detects: &["**/*.csproj", "**/*.fsproj", "**/*.vbproj"],
    }
}

/// Importing assets reads files; restoring runs the repository's NuGet configuration and MSBuild.
pub fn requires_trust(inputs: &Value) -> bool {
    inputs.get("assetsPaths").is_none()
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    let mut hints = named_or(inputs, &["projects"], under(".", &["**/*.csproj", "**/*.fsproj", "**/*.vbproj"]));
    hints.extend(under(
        ".",
        &[
            "**/Directory.Packages.props",
            "**/Directory.Build.props",
            "**/Directory.Build.targets",
            "**/packages.lock.json",
            "**/NuGet.config",
            "**/nuget.config",
            "global.json",
        ],
    ));
    named_or(inputs, &["assetsPaths"], hints)
}

pub fn collect(cx: &Context) -> Result<Value> {
    let d = cx.definition();
    let restore = d["inputs"].get("assetsPaths").is_none();
    let (assets, skipped) = if restore { restored(cx, d)? } else { (imported(cx, d)?, vec![]) };
    graph(assets, restore, &skipped)
}

/// The declared assets files of the revision. One a checkout has on disk but Git
/// ignores isn't part of the revision, so it is named rather than treated as missing.
/// Each is the project at the longest end of its recorded `projectPath` that is a
/// file of the revision, so it has the identity a restore gives it, wherever it was
/// restored; else, or when several assets files are that project's, its own path.
fn imported(cx: &Context, d: &Value) -> Result<Vec<Project>> {
    let declared = strings(&d["inputs"]["assetsPaths"], "inputs.assetsPaths")?;
    ensure!(!declared.is_empty(), "inputs.assetsPaths must name at least one assets file");
    let mut read: Vec<(String, Value, Option<String>)> = vec![];
    let mut files: Option<BTreeSet<&str>> = None;
    for filename in declared {
        let filename = normalized(cx, &filename)?;
        if read.iter().any(|(other, ..)| *other == filename) {
            continue;
        }
        // A revision without a declared assets file (before its project was added) has no packages there.
        if cx.subject_exists(&filename)? {
            let model = cx.read_json(&filename)?;
            let restore = &model["project"]["restore"];
            let recorded = restore["projectPath"].as_str().or_else(|| restore["projectUniqueName"].as_str());
            let path = match recorded {
                Some(recorded) => {
                    let files = match &files {
                        Some(files) => files,
                        None => files.insert(cx.files()?.iter().map(String::as_str).collect()),
                    };
                    located(recorded, files)
                }
                None => None,
            };
            read.push((filename, model, path));
        } else if ignored(cx, &filename) {
            bail!(
                "{filename} is ignored by Git, so it isn't part of the revision. Omit inputs.assetsPaths to restore each revision with the repository's dotnet (requires --trust), or commit the assets"
            );
        }
    }
    // Whichever order they are listed in, assets files of one project are each told apart by where they are.
    let shared = |path: &String| read.iter().filter(|(.., other)| other.as_ref() == Some(path)).count() > 1;
    let unique: Vec<bool> = read
        .iter()
        .map(|(.., path)| path.as_ref().is_some_and(|path| !shared(path)))
        .collect();
    Ok(read
        .into_iter()
        .zip(unique)
        .map(|((source, assets, file), unique)| Project {
            path: file.clone().filter(|_| unique).unwrap_or_else(|| source.clone()),
            file: file.unwrap_or_else(|| source.clone()),
            source,
            assets,
        })
        .collect())
}

/// Whether a checkout has `relative` on disk although it isn't one of the revision's files.
fn ignored(cx: &Context, relative: &str) -> bool {
    matches!(cx.mode(), "in-place" | "workspace")
        && cx
            .directory()
            .and_then(|root| path(root, relative, false, false).ok())
            .is_some_and(|file| file.is_file())
}

/// Restores each project of the revision with the repository's `dotnet`, writing
/// its assets to a private folder rather than the project's `obj/`. Each restore
/// covers only its project (`RestoreRecursive=false`): referenced projects are
/// restored as projects of their own, and their assets never overwrite another's.
/// A Windows-only project the SDK refuses on this operating system is restored
/// again with [`WINDOWS_TARGETING`]. A project that can't be restored on its own
/// is skipped and returned as a limitation saying why, rather than failing every
/// other project's restore: one that needs a workload this .NET installation
/// lacks, restores from a package feed that can't be reached or refuses access (a
/// docs sample's private feed, say), is Windows-only and still can't be restored
/// here, or needs properties its build passes (a version, or the SDK it imports
/// only when one is set), which fails or writes no assets.
fn restored(cx: &Context, d: &Value) -> Result<(Vec<Project>, Vec<String>)> {
    cx.require_trust()?;
    let projects = match d["inputs"].get("projects") {
        Some(value) => {
            let mut present = vec![];
            let declared = strings(value, "inputs.projects")?;
            ensure!(!declared.is_empty(), "inputs.projects must name at least one project file");
            for project in declared {
                // The project's identity, however it is spelled (`./src/App/App.csproj`).
                let project = normalized(cx, &project)?;
                if !present.contains(&project) && cx.subject_exists(&project)? {
                    present.push(project);
                }
            }
            present
        }
        None => {
            let found: Vec<String> = cx
                .files()?
                .iter()
                .filter(|file| PROJECT_EXTENSIONS.iter().any(|extension| file.ends_with(extension)))
                .cloned()
                .collect();
            // A revision without any (before the first was added) has no packages.
            let patterns = PROJECT_EXTENSIONS.map(|extension| format!("**/*{extension}"));
            cx.subject_matches_any(&patterns.each_ref().map(String::as_str), &found)?;
            found
        }
    };
    // A revision without projects (before the first was added) has no packages.
    if projects.is_empty() {
        return Ok((vec![], vec![]));
    }
    let root = cx.root();
    let scratch = Scratch::temporary("nuget")?;
    let mut dotnet = Dotnet::new(cx, &scratch.0)?;
    let (mut assets, mut skipped) = (vec![], vec![]);
    for (index, project) in projects.iter().enumerate() {
        let file = path(root, project, false, false)?;
        dotnet.use_packages(cx, file.parent().unwrap_or(root), &scratch.0)?;
        let output = scratch.0.join("assets").join(index.to_string());
        let arguments = |windows: bool| {
            let mut arguments = vec![
                "restore".into(),
                file.to_string_lossy().into_owned(),
                "-p:RestoreRecursive=false".into(),
                projections_extractor_dotnet_support::NO_AUDIT.into(),
            ];
            if windows {
                arguments.push(WINDOWS_TARGETING.into());
            }
            arguments.extend([
                // MSBuild expects the trailing separator.
                format!("-p:MSBuildProjectExtensionsPath={}{}", output.display(), std::path::MAIN_SEPARATOR),
                "-nodeReuse:false".into(),
                "--disable-build-servers".into(),
                "--nologo".into(),
                "--verbosity".into(),
                "quiet".into(),
            ]);
            arguments
        };
        // Why a restore failed is told from all it said; only then is its report abridged.
        let mut restore = dotnet.run_unabridged(cx, root, arguments(false), None);
        let windows = restore.as_ref().is_err_and(|error| {
            projections_extractor_dotnet_support::said_in_full(error)
                .lines()
                .any(|line| line.contains("error") && line.contains(&format!("{WINDOWS_ONLY}: ")))
        });
        if windows {
            let _ = std::fs::remove_dir_all(&output);
            restore = dotnet.run_unabridged(cx, root, arguments(true), None);
        }
        if let Err(error) = &restore {
            skipped.push(skip(project, error).unwrap_or_else(|| {
                if windows {
                    windows_skip(project, error)
                } else {
                    failed(project, error)
                }
            }));
            continue;
        }
        if !output.join("project.assets.json").is_file() {
            skipped.push(format!(
                "Skipped {project}: restoring it wrote no assets, as for a project that imports the .NET SDK only when its build sets a property."
            ));
            continue;
        }
        let model = read_json(&output, "project.assets.json")?;
        if let Some(error) = logged_error(&model) {
            skipped.push(format!("Skipped {project} ({error}): restoring it failed."));
            continue;
        }
        assets.push(Project {
            path: project.clone(),
            file: project.clone(),
            source: project.clone(),
            assets: model,
        });
    }
    // What MSBuild and NuGet said names the checkout's files by their absolute paths.
    let skipped: Vec<String> = skipped.iter().map(|reason| unrooted(cx, reason)).collect();
    ensure!(
        !assets.is_empty() || skipped.is_empty(),
        "No project could be restored. {} Install the workloads they need (dotnet workload restore), extract Windows-only projects on Windows, grant the restore access to the feeds, grant the environment variables that set the properties their build passes, or list the projects to restore in inputs.projects",
        skipped.join(" ")
    );
    Ok((assets, skipped))
}

/// The limitation that skips `project`, when its failed restore needs a workload
/// this installation lacks or a feed that can't be reached or refuses access.
fn skip(project: &str, error: &anyhow::Error) -> Option<String> {
    let said = projections_extractor_dotnet_support::said_in_full(error);
    let errors: Vec<&str> = said.lines().filter(|line| line.contains("error")).collect();
    if let Some(workload) = errors.iter().find_map(|line| coded(line, &MISSING_WORKLOAD)) {
        return Some(format!(
            "Skipped {project} ({workload}): it needs a .NET workload this installation lacks."
        ));
    }
    // A feed NuGet ignored after failing to reach it is a warning (NU1801), and the
    // package it would have provided then can't be found (NU1101): that feed is why.
    let diagnostics: Vec<&str> = said
        .lines()
        .filter(|line| line.contains("error") || line.contains("warning"))
        .collect();
    let feed = diagnostics.iter().find_map(|line| coded(line, &UNREACHABLE_FEED)).or_else(|| {
        diagnostics
            .iter()
            .find(|line| REFUSED.iter().any(|status| line.contains(status)))
            .map(|line| {
                message(
                    line.rsplit_once("error : ")
                        .or_else(|| line.rsplit_once("error: "))
                        .map_or(*line, |(_, said)| said),
                )
            })
    })?;
    Some(format!(
        "Skipped {project} ({feed}): a package feed it restores from couldn't be reached or refused access."
    ))
}

/// The limitation that skips the Windows-only `project` whose restore with
/// [`WINDOWS_TARGETING`] failed too, naming its first error: still [`WINDOWS_ONLY`]
/// when the project overrides the property, or what else it failed with, such as
/// a Windows targeting pack its feeds don't have.
fn windows_skip(project: &str, error: &anyhow::Error) -> String {
    match first_error(error) {
        // Its message says to set EnableWindowsTargeting, which the restore already did.
        Some(said) if said.starts_with(WINDOWS_ONLY) => format!(
            "Skipped {project} ({WINDOWS_ONLY}): it targets Windows, which this operating system can't restore it for even with EnableWindowsTargeting."
        ),
        Some(said) => format!(
            "Skipped {project} ({said}): it targets Windows, and restoring it on this operating system with EnableWindowsTargeting failed."
        ),
        None => {
            format!("Skipped {project}: it targets Windows, and restoring it on this operating system with EnableWindowsTargeting failed.")
        }
    }
}

/// The limitation that skips `project`, whose restore failed for any other reason
/// (a package version from a property only its build passes, NU1015, say), naming
/// its first error.
fn failed(project: &str, error: &anyhow::Error) -> String {
    match first_error(error) {
        Some(said) => format!("Skipped {project} ({said}): restoring it failed."),
        None => format!("Skipped {project}: restoring it failed."),
    }
}

/// The first error the failed `dotnet` command in `error`'s chain reported, without
/// the paths MSBuild puts around it: `NU1015: The following PackageReference item(s)
/// do not have a version specified: Example`.
fn first_error(error: &anyhow::Error) -> Option<String> {
    projections_extractor_dotnet_support::said_in_full(error).lines().find_map(|line| {
        let (_, said) = line.split_once(" error ").or_else(|| line.split_once("error "))?;
        let said = message(said.trim_start_matches([':', ' ']));
        (!said.is_empty()).then_some(said)
    })
}

/// The first error a restore logged in its `assets`, as `code: message`.
fn logged_error(assets: &Value) -> Option<String> {
    assets["logs"].as_array()?.iter().find(|log| log["level"] == "Error").map(|log| {
        let said = message(log["message"].as_str().unwrap_or_default());
        match log["code"].as_str() {
            Some(code) => format!("{code}: {said}"),
            None => said,
        }
    })
}

/// The error with one of `codes` that `line` reports, without the paths MSBuild
/// puts around it (they differ between checkouts): `NETSDK1147: To build this
/// project, the following workloads must be installed: maui-android`.
fn coded(line: &str, codes: &[&str]) -> Option<String> {
    codes.iter().find_map(|code| {
        let (_, said) = line.split_once(&format!("{code}: "))?;
        Some(format!("{code}: {}", message(said)))
    })
}

/// An error message without MSBuild's trailing `[project]` or a feed URL's
/// credentials (`https://user:token@host/…`).
fn message(said: &str) -> String {
    let said = said.trim();
    let said = match said.rfind(" [") {
        Some(at) if said.ends_with(']') => &said[..at],
        _ => said,
    };
    projections_extractor_dotnet_support::without_credentials(said.trim_end())
}

/// The resolved graph of every project's assets. `skipped` are the limitations
/// naming the projects a restore left out, with why.
fn graph(projects: Vec<Project>, restore: bool, skipped: &[String]) -> Result<Value> {
    let (mut nodes, mut edges) = (vec![], vec![]);
    let mut names = vec![];
    for Project { source, assets, .. } in &projects {
        ensure!(
            assets["version"] == 3 || assets["version"] == 4,
            "Unsupported NuGet assets version {}; expected version 3 or 4",
            assets["version"]
        );
        for log in array(assets.get("logs").unwrap_or(&json!([])), "assets.logs")? {
            ensure!(
                object(log, "restore log")?.get("level") != Some(&json!("Error")),
                "NuGet assets contain restore errors: {source}"
            );
        }
        object(&assets["project"], "assets.project")?;
        object(&assets["project"]["restore"], "assets.project.restore")?;
        names.push(text(&assets["project"]["restore"]["projectName"], "restore.projectName")?);
    }
    let paths: Vec<&str> = projects.iter().map(|project| project.path.as_str()).collect();
    let labels = labels(&names, &paths);
    // A project reference names the project file relative to the referencing project's directory.
    let by_path: BTreeMap<&str, String> = paths.iter().map(|path| (*path, key(&["nuget-project", path]))).collect();
    let mut by_name: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for (name, path) in names.iter().zip(&paths) {
        by_name.entry(name.to_lowercase()).or_default().push(path);
    }
    for (
        (
            Project {
                path, file, assets: model, ..
            },
            name,
        ),
        label,
    ) in projects.iter().zip(&names).zip(&labels)
    {
        let project = &model["project"];
        let project_id = key(&["nuget-project", path]);
        nodes.push(json!({"id":project_id,"kind":"project","label":label,"data":{"name":name,"path":path},"confidence":"authoritative"}));
        let frameworks = object(&project["frameworks"], "project.frameworks")?;
        let libraries = object(&model["libraries"], "assets.libraries")?;
        for (target, resolved) in object(&model["targets"], "assets.targets")? {
            let tfm = target.split('/').next().unwrap();
            let framework = frameworks
                .get(tfm)
                .or_else(|| frameworks.values().find(|f| f["targetAlias"] == tfm))
                .with_context(|| format!("NuGet target {target} has no project framework"))?;
            object(framework, "framework")?;
            let framework_name = if model["version"] == 4 {
                text(&framework["framework"], "NuGet v4 framework.framework")?
            } else {
                tfm
            };
            let framework_id = key(&["nuget-target", path, target]);
            nodes.push(json!({"id":framework_id,"kind":"target-framework","label":target,"data":{"framework":framework_name},"confidence":"authoritative"}));
            edges.push(relationship("targets", &project_id, &framework_id));
            let resolved = object(resolved, &format!("target {target}"))?;
            let mut packages = BTreeMap::new();
            let mut project_references = BTreeSet::new();
            for (identity, info) in resolved {
                let (package_name, version) = identity
                    .rsplit_once('/')
                    .filter(|(n, _)| !n.is_empty())
                    .with_context(|| format!("Invalid NuGet resolved identity {identity}"))?;
                let lib = libraries.get(identity).with_context(|| format!("Missing libraries.{identity}"))?;
                object(info, "target library")?;
                object(lib, "library")?;
                let kind = text(info.get("type").unwrap_or(&lib["type"]), "library.type")?;
                // NuGet package IDs are case-insensitive, and the version is data, so a
                // version bump is one modified package.
                let id = key(&["nuget-library", path, target, &package_name.to_lowercase()]);
                ensure!(
                    packages.insert(package_name.to_lowercase(), id.clone()).is_none(),
                    "Ambiguous NuGet resolution for {package_name}"
                );
                nodes.push(
                    json!({"id":id,"kind":if kind=="project"{"project-reference"}else{"package"},"label":package_name,
                    "data":{"version":version,"target":target,"type":kind},"confidence":"authoritative"}),
                );
                edges.push(relationship("resolved", &framework_id, &id));
                if kind == "project" {
                    project_references.insert(package_name.to_lowercase());
                    // The project it references, by its path; else by its name, when only one project has it.
                    // `path` can name a project.json beside the project file `msbuildProject` names.
                    let referenced = lib["msbuildProject"]
                        .as_str()
                        .or_else(|| lib["path"].as_str())
                        .and_then(|relative| joined(file, relative))
                        .and_then(|referenced| by_path.get(referenced.as_str()).cloned())
                        .or_else(|| match by_name.get(&package_name.to_lowercase()).map(Vec::as_slice) {
                            Some([only]) => Some(by_path[only].clone()),
                            _ => None,
                        });
                    if let Some(referenced) = referenced {
                        edges.push(relationship("references-project", &id, &referenced));
                    }
                }
            }
            for (identity, info) in resolved {
                let from = &packages[&identity.rsplit_once('/').unwrap().0.to_lowercase()];
                for dependency in object(info.get("dependencies").unwrap_or(&json!({})), "library.dependencies")?.keys() {
                    let to = packages
                        .get(&dependency.to_lowercase())
                        .with_context(|| format!("Unresolved NuGet dependency {dependency} in {target}"))?;
                    edges.push(relationship("depends-on", from, to));
                }
            }
            for dependency in object(framework.get("dependencies").unwrap_or(&json!({})), "framework.dependencies")?.keys() {
                let to = packages
                    .get(&dependency.to_lowercase())
                    .with_context(|| format!("Unresolved direct NuGet dependency {dependency}"))?;
                edges.push(relationship("direct-dependency", &framework_id, to));
            }
            // A framework's project references are direct dependencies too: its dependency group names them
            // (`Domain >= 1.0.0`) beside its package references.
            let empty = json!([]);
            let group = model["projectFileDependencyGroups"].get(tfm).unwrap_or(&empty);
            edges.extend(
                array(group, "projectFileDependencyGroups")?
                    .iter()
                    .filter_map(|entry| Some(entry.as_str()?.split_whitespace().next()?.to_lowercase()))
                    .filter(|name| project_references.contains(name))
                    .map(|name| relationship("direct-dependency", &framework_id, &packages[&name])),
            );
        }
    }
    let mut limitations = vec![
        if restore {
            "Each revision is restored with the repository's NuGet configuration and feeds, so floating versions resolve to what the feeds offer when it is extracted."
        } else {
            "Requires an existing successful restore; no restore is executed."
        }
        .to_owned(),
    ];
    limitations.extend(skipped.iter().cloned());
    Ok(extraction(
        "graph/v0",
        nodes,
        unique_relationships(edges),
        Some(json!({"source":"NuGet project.assets.json","effective":true,"limitations":limitations})),
    ))
}
