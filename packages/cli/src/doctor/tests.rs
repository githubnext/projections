use super::*;

#[test]
fn a_workspace_listing_that_fails_warns_rather_than_counting_none() {
    let workspace = json!({"strategy": "worktree", "source": "default", "reason": "a Git worktree"});
    let kept = json!({"workspace": workspace, "workspaces": [{}, {}]});
    let failed = json!({"workspace": workspace, "workspacesError": "Cannot list the workspaces: permission denied"});
    let workspace_item = |report: &Value| {
        environment_items(report, false)
            .into_iter()
            .find(|item| item["title"] == "Workspace")
            .unwrap()
    };
    assert_eq!(workspace_item(&kept)["status"], "pass");
    assert!(workspace_item(&kept)["message"].as_str().unwrap().ends_with("2 kept"));
    let item = workspace_item(&failed);
    assert_eq!(item["status"], "warn");
    assert!(item["message"].as_str().unwrap().contains("permission denied"), "{item}");
}

#[test]
fn a_lockfile_newer_than_its_extractor_reads_fails_once_before_it_runs() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("package.json"), r#"{"name":"app","workspaces":["packages/*"]}"#).unwrap();
    std::fs::write(
        root.path().join("bun.lock"),
        r#"{"lockfileVersion": 4, "workspaces": {}, "packages": {}}"#,
    )
    .unwrap();
    let definition = json!({"id": "workspace-dependencies", "extractor": "workspace-dependencies"});
    // Explore finds the same need of the candidate this definition adopts; doctor says it once.
    let files = ["bun.lock".to_owned(), "package.json".to_owned()];
    let message = lockfiles::unsupported(root.path(), &files, &definition).unwrap();
    let candidate =
        json!({"adopted": "workspace-dependencies", "definition": definition, "needs": [{"kind": "install", "message": message}]});
    let report = projection(
        &Runner::new(root.path().into(), false),
        root.path(),
        &files,
        &definition,
        &extractors::catalog(),
        std::slice::from_ref(&candidate),
        &json!({}),
        &[],
    );
    let found: Vec<&Value> = report["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["message"] == message.as_str())
        .collect();
    assert_eq!(found.len(), 1, "{report}");
    assert_eq!((&found[0]["status"], &found[0]["title"]), (&json!("fail"), &json!("Lockfile")));
    assert!(message.starts_with("Cannot read bun.lock: lockfileVersion 4 is newer"), "{message}");
    assert_eq!(report["ok"], false);
    // A script that adopts the definition reads what it composes, not the proposal: the proposal's need is gone.
    let scripted = json!({"id": "workspace-dependencies", "extractor": {"builtin": "workspace-dependencies", "script": "extract.star"}});
    let report = projection(
        &Runner::new(root.path().into(), false),
        root.path(),
        &files,
        &scripted,
        &extractors::catalog(),
        &[candidate],
        &json!({}),
        &[],
    );
    assert!(
        !report["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["message"] == message.as_str()),
        "{report}"
    );
}

#[test]
fn aspire_app_model_needs_nothing_installed_on_a_checkout_without_csharp() {
    let root = tempfile::tempdir().unwrap();
    let definition = json!({"id": "app-model", "extractor": "aspire-app-model"});
    let without = ["README.md".to_owned(), "src/app.py".to_owned()];
    assert!(dotnet::reads_no_csharp(&definition, &without));
    assert!(!dotnet::reads_no_csharp(&definition, &["src/Shop.AppHost/AppHost.cs".to_owned()]));
    assert!(!dotnet::reads_no_csharp(&json!({"extractor": "dotnet-di"}), &without));
    // Whatever `dotnet` this machine has, or none, nothing about it is asked of a checkout the built-in draws absent.
    let report = projection(
        &Runner::new(root.path().into(), false),
        root.path(),
        &without,
        &definition,
        &extractors::catalog(),
        &[],
        &json!({}),
        &[],
    );
    let items = report["items"].as_array().unwrap();
    assert!(
        !items
            .iter()
            .any(|item| item["title"] == ".NET runtime" || item["message"].as_str().is_some_and(|message| message.contains("dotnet"))),
        "{report}"
    );
}

#[test]
fn a_built_in_given_a_script_that_reads_files_only_needs_no_toolchain() {
    let scripted = json!({"id": "deps", "extractor": {"builtin": "workspace-dependencies", "script": "extract.star"}});
    assert!(!super::needs_toolchains(&[scripted]));
    assert!(!super::needs_toolchains(&[
        json!({"id": "deps", "extractor": "workspace-dependencies"})
    ]));
    assert!(super::needs_toolchains(&[
        json!({"id": "x", "extractor": {"command": ["node", "x.mjs"]}})
    ]));
    // NuGet imports committed assets files without `dotnet`, and restores with it, scripted or not.
    let nuget =
        |inputs: Value| json!({"id": "deps", "extractor": {"builtin": "nuget-dependencies", "script": "extract.star"}, "inputs": inputs});
    assert!(!super::needs_toolchains(&[nuget(
        json!({"assetsPaths": ["obj/project.assets.json"]})
    )]));
    assert!(super::needs_toolchains(&[nuget(json!({}))]));
}

/// A custom extractor's bare Python launcher is asked with the variables its definition grants, their values doctor's
/// runner's, as the command runs: a version manager's shim that runs Python 3 only for the version a variable selects
/// is found once it's granted.
#[cfg(unix)]
#[test]
fn a_custom_extractors_python_launcher_is_asked_with_its_granted_variables() {
    let (checkout, machine) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    crate::test_support::write_executable(
        &machine.path().join("python"),
        "#!/bin/sh\n[ \"$PYENV_VERSION\" = 3 ] && echo Python 3.12.0\n",
    );
    // An installed version 3, outside the checkout, as the probe places what `PYENV_VERSION` selects.
    let pyenv = machine.path().join("pyenv");
    std::fs::create_dir_all(pyenv.join("versions").join("3")).unwrap();
    let runner = Runner::new(checkout.path().into(), false).with_variables(BTreeMap::from([
        ("PYENV_VERSION".to_owned(), "3".to_owned()),
        ("PYENV_ROOT".to_owned(), pyenv.to_string_lossy().into_owned()),
    ]));
    let status = |execution: Value| {
        let definition = json!({"extractor": {"command": ["python3", "-c", "pass"]}, "execution": execution});
        command_extractor(&runner, checkout.path(), checkout.path(), &definition, machine.path().as_os_str())["status"].clone()
    };
    assert_eq!(status(json!({"environment": ["PYENV_VERSION", "PYENV_ROOT"]})), "pass");
    assert_eq!(status(json!({})), "fail");
}
