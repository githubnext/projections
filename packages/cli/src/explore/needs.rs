//! What a proposal's toolchain needs installed before it can extract, as `projections doctor` finds it for an adopted
//! definition: a `dotnet` with an SDK the project's `global.json` accepts (and its target framework's runtime, when
//! its build runs the application), the rustup toolchain its
//! `rust-toolchain.toml` pins, and each program its extractor runs (`terraform`, `helm`). Each is an `install` need,
//! beside those the TypeScript proposals find.

use crate::doctor::{dotnet, toolchains};
use serde_json::{Value, json};
use std::path::Path;

/// Adds each candidate's missing toolchain to its `needs`.
pub(super) fn toolchains(root: &Path, candidates: &mut [Value]) {
    let project = crate::project::directory(root);
    let variable = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    for candidate in candidates {
        let found = of(root, &project, &candidate["definition"], variable);
        if found.is_empty() {
            continue;
        }
        if !candidate["needs"].is_array() {
            candidate["needs"] = json!([]);
        }
        let needs = candidate["needs"].as_array_mut().expect("needs is an array");
        needs.extend(found.into_iter().map(|message| json!({"kind": "install", "message": message})));
    }
}

/// Why a candidate needs `--trust`, for the list: the prepare steps it runs, or its extractor's running repository code.
pub(super) fn trust_note(candidate: &Value) -> Option<String> {
    match candidate["prepares"].as_array() {
        Some(steps) => Some(format!(
            "runs the environment's prepare steps ({}), which run repository code: --trust",
            steps.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")
        )),
        None => (candidate["requiresTrust"] == true).then(|| "runs repository code: --trust".to_owned()),
    }
}

/// What the `definition` of the project at `project`, in the checkout at `root`, needs installed; `variable` reads
/// this process's environment.
fn of(root: &Path, project: &Path, definition: &Value, variable: impl Fn(&str) -> Option<String> + Copy) -> Vec<String> {
    let mut found: Vec<String> = dotnet::need(root, project, definition).into_iter().collect();
    found.extend(dotnet::runtime_need(root, project, definition));
    found.extend(crate::doctor::programs::missing(project, definition, variable));
    // rustup reads the pin from where Cargo runs: the manifest's directory, or above it.
    let manifest = definition["inputs"]["manifestPath"]
        .as_str()
        .and_then(|manifest| project.join(manifest).parent().map(Path::to_owned))
        .unwrap_or_else(|| project.to_owned());
    let pinned = toolchains::pinned_toolchain(&manifest);
    found.extend(
        toolchains::rustup_toolchain(definition, pinned, toolchains::granted(definition, variable))
            .and_then(|item| item["message"].as_str().map(str::to_owned)),
    );
    found
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn proposals_need_the_toolchain_their_project_pins() {
        let project = tempfile::tempdir().unwrap();
        let rustup = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(rustup.path().join("toolchains/1.90.0-x86_64-unknown-linux-gnu")).unwrap();
        std::fs::write(project.path().join("rust-toolchain.toml"), "[toolchain]\nchannel = \"1.91.0\"\n").unwrap();
        let home = rustup.path().to_string_lossy().into_owned();
        let variable = |name: &str| (name == "RUSTUP_HOME").then(|| home.clone());
        let deps = json!({"id": "cargo-dependencies", "extractor": "cargo-dependencies", "execution": {"environment": ["RUSTUP_HOME"]}});
        let found = super::of(project.path(), project.path(), &deps, variable);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("rustup toolchain install 1.91.0"), "{found:?}");
        std::fs::write(project.path().join("rust-toolchain.toml"), "[toolchain]\nchannel = \"1.90.0\"\n").unwrap();
        assert!(super::of(project.path(), project.path(), &deps, variable).is_empty());

        // A .NET proposal whose dotnet isn't there needs it.
        let missing = rustup.path().join("missing").join("dotnet").display().to_string();
        let api = json!({"extractor": "dotnet-public-api", "inputs": {"project": "App.csproj", "dotnet": missing}});
        let found = super::of(project.path(), project.path(), &api, variable);
        assert!(found[0].contains(&missing), "{found:?}");
    }

    #[cfg(unix)]
    #[test]
    fn proposals_need_the_runtime_their_build_runs_the_application_on() {
        use std::os::unix::fs::PermissionsExt;
        let tools = tempfile::tempdir().unwrap();
        let dotnet = tools.path().join("dotnet");
        std::fs::write(
            &dotnet,
            "#!/bin/sh\ncase \"$1\" in\n--list-sdks) echo '11.0.100 [/opt/dotnet/sdk]';;\n--list-runtimes) echo 'Microsoft.NETCore.App 11.0.0 [/opt/dotnet/shared]';;\nesac\n",
        )
        .unwrap();
        std::fs::set_permissions(&dotnet, std::fs::Permissions::from_mode(0o755)).unwrap();
        let project = tempfile::tempdir().unwrap();
        std::fs::write(
            project.path().join("Api.csproj"),
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup><ItemGroup><PackageReference Include=\"Microsoft.Extensions.ApiDescription.Server\" /></ItemGroup></Project>",
        )
        .unwrap();
        let api = json!({"extractor": "dotnet-public-api", "inputs": {"project": "Api.csproj", "dotnet": dotnet.display().to_string()}});
        let found = super::of(project.path(), project.path(), &api, |_| None);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("install the .NET 10.0 runtime or SDK"), "{found:?}");
    }
}
