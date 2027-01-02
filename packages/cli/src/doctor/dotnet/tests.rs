use super::{Pin, Version, sdks, unmet};
use serde_json::json;

fn pin(sdk: serde_json::Value) -> Pin {
    Pin::read("/repo/global.json".into(), &json!({ "sdk": sdk })).unwrap()
}

fn accepts(sdk: serde_json::Value, version: &str) -> bool {
    pin(sdk).accepts(&Version::parse(version).unwrap())
}

#[test]
fn roll_forward_policies_accept_what_the_sdk_resolver_does() {
    // Without a policy, `patch`: later patches of the same feature band only.
    let default = json!({"version": "10.0.100"});
    assert!(accepts(default.clone(), "10.0.100"));
    assert!(accepts(default.clone(), "10.0.105"));
    assert!(!accepts(default.clone(), "10.0.200"));
    assert!(!accepts(default.clone(), "11.0.100"));
    assert!(!accepts(json!({"version": "10.0.104"}), "10.0.103"));
    let feature = json!({"version": "10.0.104", "rollForward": "latestFeature"});
    assert!(accepts(feature.clone(), "10.0.300"));
    assert!(!accepts(feature.clone(), "10.0.103"));
    assert!(!accepts(feature, "10.1.100"));
    let minor = json!({"version": "8.0.100", "rollForward": "minor"});
    assert!(accepts(minor.clone(), "8.1.100"));
    assert!(!accepts(minor, "9.0.100"));
    assert!(accepts(json!({"version": "8.0.100", "rollForward": "latestMajor"}), "11.0.100"));
    assert!(!accepts(json!({"version": "8.0.100", "rollForward": "latestMajor"}), "7.0.400"));
    assert!(!accepts(json!({"version": "8.0.302", "rollForward": "disable"}), "8.0.303"));
    // Prereleases come before their release, and only count when allowed.
    let preview = json!({"version": "10.0.100-rc.1.25451.107", "rollForward": "latestFeature"});
    assert!(accepts(preview.clone(), "10.0.100"));
    assert!(accepts(preview.clone(), "10.0.100-rc.2.25502.107"));
    assert!(!accepts(preview, "10.0.100-preview.7.25380.108"));
    assert!(!accepts(
        json!({"version": "10.0.100", "rollForward": "latestMajor", "allowPrerelease": false}),
        "11.0.100-preview.1.26104.118"
    ));
    // A version or policy the resolver would reject pins nothing this can judge.
    assert!(Pin::read("g".into(), &json!({"sdk": {"version": "10.0"}})).is_none());
    assert!(Pin::read("g".into(), &json!({"sdk": {"version": "10.0.100", "rollForward": "sideways"}})).is_none());
    assert!(Pin::read("g".into(), &json!({"sdk": {"allowPrerelease": false}})).is_none());
}

#[test]
fn an_sdk_global_json_pins_that_isnt_installed_is_reported() {
    let listed = sdks("11.0.100 [/usr/share/dotnet/sdk]\n");
    assert_eq!(listed, ["11.0.100"]);
    let pinned = pin(json!({"version": "10.0.100", "rollForward": "latestFeature"}));
    let message = unmet(&pinned, "global.json", "/usr/bin/dotnet", || Some(listed.clone())).unwrap();
    assert!(
        message.contains(
            "pins .NET SDK 10.0.100 (rollForward latestFeature: 10.0.100 or a later 10.0 SDK), but /usr/bin/dotnet has only 11.0.100"
        ),
        "{message}"
    );
    assert_eq!(
        unmet(&pinned, "global.json", "dotnet", || Some(vec!["8.0.400".into(), "10.0.203".into()])),
        None
    );
    // Unable to list the SDKs, it says nothing rather than guessing.
    assert_eq!(unmet(&pinned, "global.json", "dotnet", || None), None);
}

#[test]
fn the_nearest_global_json_pins_the_sdk_and_its_paths_hold_sdks() {
    let root = tempfile::tempdir().unwrap();
    let project = root.path().join("src/App");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        root.path().join("global.json"),
        "{\n  // as CI\n  \"sdk\": {\"version\": \"10.0.100\", \"rollForward\": \"latestFeature\", \"paths\": [\".dotnet\"],},\n}\n",
    )
    .unwrap();
    let found = Pin::find(&project).unwrap();
    assert_eq!(found.written, "10.0.100");
    // Only `.dotnet` is searched, not the host's SDKs.
    let host = || Some(vec!["10.0.100".to_owned()]);
    assert!(unmet(&found, "global.json", "dotnet", host).unwrap().contains("has no SDK"));
    std::fs::create_dir_all(root.path().join(".dotnet/sdk/10.0.102")).unwrap();
    assert_eq!(unmet(&found, "global.json", "dotnet", host), None);
    // A nearer global.json replaces it.
    std::fs::write(project.join("global.json"), r#"{"sdk": {"version": "9.0.100"}}"#).unwrap();
    assert_eq!(Pin::find(&project).unwrap().written, "9.0.100");
}

#[test]
fn only_definitions_that_run_dotnet_need_an_sdk() {
    let root = tempfile::tempdir().unwrap();
    let checkout = root.path();
    std::fs::write(
        checkout.join("global.json"),
        r#"{"sdk": {"version": "1.0.100", "rollForward": "disable"}}"#,
    )
    .unwrap();
    let need = |definition: serde_json::Value| super::need(checkout, checkout, &[], &definition);
    assert_eq!(
        need(json!({"extractor": "efcore-schema", "inputs": {"snapshot": "schema.json"}})),
        None
    );
    assert_eq!(need(json!({"extractor": "rails-schema"})), None);
    // A command's dotnet may run an application on the runtime alone; doctor checks its program elsewhere.
    assert_eq!(need(json!({"extractor": {"command": ["dotnet", "extractor.dll"]}})), None);
    // The checkout's own dotnet isn't run to ask, however it is named.
    std::fs::create_dir_all(checkout.join(".dotnet")).unwrap();
    std::fs::write(checkout.join(".dotnet/dotnet"), "").unwrap();
    for dotnet in ["./.dotnet/dotnet".to_owned(), checkout.join(".dotnet/dotnet").display().to_string()] {
        let own = json!({"extractor": "dotnet-public-api", "inputs": {"project": "App.csproj", "dotnet": dotnet}});
        assert_eq!(need(own), None);
    }
    let elsewhere = tempfile::tempdir().unwrap();
    let missing = elsewhere.path().join("dotnet").display().to_string();
    let absent = json!({"extractor": "dotnet-public-api", "inputs": {"project": "App.csproj", "dotnet": missing}});
    assert!(need(absent).unwrap().contains("doesn't exist"));
}

#[cfg(unix)]
#[test]
fn the_pins_the_sdk_commands_resolve_are_checked() {
    use std::os::unix::fs::PermissionsExt;
    let tools = tempfile::tempdir().unwrap();
    let dotnet = tools.path().join("dotnet");
    std::fs::write(&dotnet, "#!/bin/sh\necho '11.0.100 [/opt/dotnet/sdk]'\n").unwrap();
    std::fs::set_permissions(&dotnet, std::fs::Permissions::from_mode(0o755)).unwrap();
    let root = tempfile::tempdir().unwrap();
    let checkout = root.path();
    std::fs::create_dir_all(checkout.join("src/App")).unwrap();
    std::fs::write(checkout.join("global.json"), r#"{"sdk": {"version": "10.0.100"}}"#).unwrap();
    std::fs::write(checkout.join("src/App/global.json"), r#"{"sdk": {"version": "11.0.100"}}"#).unwrap();
    let need = |inputs: serde_json::Value| {
        let mut inputs = inputs;
        inputs["dotnet"] = json!(dotnet.display().to_string());
        super::need(checkout, checkout, &[], &json!({"extractor": "efcore-schema", "inputs": inputs}))
    };
    // The build runs from the checkout, so its pin counts though the project's own is met.
    let missing = need(json!({"project": "src/App/App.csproj"})).unwrap();
    assert!(missing.starts_with("global.json pins .NET SDK 10.0.100"), "{missing}");
    // A composition read from a built assembly runs only the helper, on the runtime.
    assert_eq!(need(json!({"assembly": "bin/App.dll"})), None);
    std::fs::write(checkout.join("global.json"), r#"{"sdk": {"version": "11.0.100"}}"#).unwrap();
    assert_eq!(need(json!({"project": "src/App/App.csproj"})), None);
    // NuGet is asked from the project's directory too.
    std::fs::write(checkout.join("src/App/global.json"), r#"{"sdk": {"version": "9.0.100"}}"#).unwrap();
    std::fs::write(checkout.join("src/App/App.csproj"), "<Project />").unwrap();
    let restore =
        json!({"extractor": "nuget-dependencies", "inputs": {"projects": ["src/App/App.csproj"], "dotnet": dotnet.display().to_string()}});
    let missing = super::need(checkout, checkout, &[], &restore).unwrap();
    assert!(missing.starts_with("src/App/global.json pins .NET SDK 9.0.100"), "{missing}");
}

#[cfg(unix)]
#[test]
fn a_nuget_restore_s_pins_are_those_of_the_projects_it_restores() {
    use std::os::unix::fs::PermissionsExt;
    let tools = tempfile::tempdir().unwrap();
    let dotnet = tools.path().join("dotnet");
    std::fs::write(&dotnet, "#!/bin/sh\necho '11.0.100 [/opt/dotnet/sdk]'\n").unwrap();
    std::fs::set_permissions(&dotnet, std::fs::Permissions::from_mode(0o755)).unwrap();
    let root = tempfile::tempdir().unwrap();
    let checkout = root.path();
    let project = checkout.join("src/App");
    for directory in ["src/App/Lib", "src/Shared"] {
        std::fs::create_dir_all(checkout.join(directory)).unwrap();
    }
    std::fs::write(checkout.join("global.json"), r#"{"sdk": {"version": "11.0.100"}}"#).unwrap();
    std::fs::write(project.join("global.json"), r#"{"sdk": {"version": "9.0.100"}}"#).unwrap();
    let restore = |inputs: serde_json::Value, files: &[String]| {
        let mut inputs = inputs;
        inputs["dotnet"] = json!(dotnet.display().to_string());
        super::need(
            checkout,
            &project,
            files,
            &json!({"extractor": "nuget-dependencies", "inputs": inputs}),
        )
    };
    // `../Shared/Shared.csproj` restores from its own directory, under the met root pin, never the projection's; a named
    // project the checkout lacks isn't restored, so the pin beside where it would be doesn't apply.
    std::fs::write(checkout.join("src/Shared/Shared.csproj"), "<Project />").unwrap();
    std::fs::create_dir_all(project.join("Missing")).unwrap();
    std::fs::write(project.join("Missing/global.json"), r#"{"sdk": {"version": "9.0.100"}}"#).unwrap();
    assert_eq!(
        restore(json!({"projects": ["../Shared/Shared.csproj", "Missing/Missing.csproj"]}), &[]),
        None
    );
    // A project the restore finds itself restores under its own pin, beside it.
    std::fs::write(project.join("global.json"), r#"{"sdk": {"version": "11.0.100"}}"#).unwrap();
    std::fs::write(project.join("Lib/global.json"), r#"{"sdk": {"version": "9.0.100"}}"#).unwrap();
    let missing = restore(json!({}), &["Lib/Lib.csproj".to_owned(), "README.md".to_owned()]).unwrap();
    assert!(missing.starts_with("Lib/global.json pins .NET SDK 9.0.100"), "{missing}");
    // One outside the definition's scope is never restored, so its pin isn't checked.
    let scoped =
        json!({"extractor": "nuget-dependencies", "inputs": {"dotnet": dotnet.display().to_string()}, "execution": {"scope": ["Other"]}});
    let files = ["Lib/Lib.csproj".to_owned(), "Other/Other.csproj".to_owned()];
    assert_eq!(super::need(checkout, &project, &files, &scoped), None);
    // A scope's glob holds what it matches, as extraction reads it: `[L]ib` holds `Lib`, whose pin is checked, though
    // the files hold a directory of its very text too. Its class names a glob character itself: `[[]L]ib` is only
    // `[L]ib`.
    let scope = |glob: &str| json!({"extractor": "nuget-dependencies", "inputs": {"dotnet": dotnet.display().to_string()}, "execution": {"scope": [glob]}});
    let files = ["Lib/Lib.csproj".to_owned(), "[L]ib/Other.csproj".to_owned()];
    let missing = super::need(checkout, &project, &files, &scope("[L]ib")).unwrap();
    assert!(missing.starts_with("Lib/global.json pins .NET SDK 9.0.100"), "{missing}");
    assert_eq!(super::need(checkout, &project, &files, &scope("[[]L]ib")), None);
}

#[cfg(unix)]
#[test]
fn a_named_dotnet_is_asked_only_when_it_would_start_as_named_outside_the_checkout() {
    use std::os::unix::fs::PermissionsExt;
    let (checkout, machine) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let named = |dotnet: &std::path::Path| json!({"dotnet": dotnet.display().to_string()});
    let dotnet = machine.path().join("dotnet");
    std::fs::write(&dotnet, "").unwrap();
    std::fs::set_permissions(&dotnet, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(super::executable(checkout.path(), &named(&dotnet)), Some(Ok(dotnet.clone())));
    std::fs::set_permissions(&dotnet, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(super::executable(checkout.path(), &named(&dotnet)), None);
}

#[cfg(unix)]
#[test]
fn doctor_never_asks_a_dotnet_in_the_checkout_whoever_found_it() {
    use std::os::unix::fs::PermissionsExt;
    let (checkout, machine) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let ran = machine.path().join("ran.txt");
    let script = format!("#!/bin/sh\necho ran >> '{}'\necho '10.0.100 [/opt/dotnet/sdk]'\n", ran.display());
    let planted = checkout.path().join("dotnet");
    let installed = machine.path().join("dotnet");
    for dotnet in [&planted, &installed] {
        std::fs::write(dotnet, &script).unwrap();
        std::fs::set_permissions(dotnet, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    // As aspire-app-model's runtime check hands it a `dotnet` its own resolver found.
    assert_eq!(super::run_host(&planted, "--list-sdks", checkout.path()), None);
    assert!(!ran.exists(), "the checkout's dotnet ran");
    assert!(super::run_host(&installed, "--list-sdks", checkout.path()).is_some());
}

#[cfg(unix)]
#[test]
fn doctor_asks_dotnet_from_a_fresh_directory_of_its_own() {
    use std::os::unix::fs::PermissionsExt;
    let (checkout, machine) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    // It answers only from a probe's own fresh, empty directory, never the shared temporary directory.
    let script = "#!/bin/sh\ncase \"$(basename \"$PWD\")\" in projections-probe-*) [ -z \"$(ls -A)\" ] && echo '10.0.100 [/opt/dotnet/sdk]';; esac\n";
    let dotnet = machine.path().join("dotnet");
    std::fs::write(&dotnet, script).unwrap();
    std::fs::set_permissions(&dotnet, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        super::run_host(&dotnet, "--list-sdks", checkout.path()).as_deref().map(str::trim),
        Some("10.0.100 [/opt/dotnet/sdk]")
    );
}
