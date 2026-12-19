//! Whether NuGet works in the environment a .NET extractor runs `dotnet` with. NuGet reads where the machine keeps
//! programs and the user's settings from the environment, and fails every restore without them: on Windows,
//! `ProgramFiles` and `APPDATA`. `dotnet --list-sdks` never reaches NuGet, so the SDK check can't tell.

use super::{BUILTINS, built, executable};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

/// The SDK's first-run changes to the machine, turned off as .NET extraction turns them off (`FIRST_RUN` in
/// dotnet-support's toolchain, which the CLI doesn't depend on): a private CLI home would make them on every probe.
const FIRST_RUN: [(&str, &str); 3] = [
    ("DOTNET_ADD_GLOBAL_TOOLS_TO_PATH", "false"),
    ("DOTNET_GENERATE_ASPNET_CERTIFICATE", "false"),
    ("DOTNET_SKIP_WORKLOAD_INTEGRITY_CHECK", "true"),
];

/// How long NuGet may take to list its folders before doctor stops asking.
const PROBE_TIMEOUT: Duration = Duration::from_secs(30);

/// How often doctor checks whether the probe has finished.
const PROBE_POLL: Duration = Duration::from_millis(10);

/// Why NuGet fails in the environment the .NET built-in `definition` runs `dotnet` with, or `None` when it works, when
/// the extractor restores nothing, or when doctor can't tell (it would run the checkout's own `dotnet`, or the probe
/// doesn't finish).
pub(crate) fn need(root: &Path, definition: &Value) -> Option<String> {
    let id = definition["extractor"].as_str()?;
    if !BUILTINS.contains(&id) || !crate::extractors::requires_trust(definition) || built(id, &definition["inputs"])?.is_empty() {
        return None;
    }
    let dotnet = executable(root, &definition["inputs"])?.ok()?;
    let granted: Vec<String> = definition["execution"]["environment"]
        .as_array()
        .map(|names| names.iter().filter_map(Value::as_str).map(str::to_owned).collect())
        .unwrap_or_default();
    let said = remembered(&dotnet, granted, |granted| {
        let scratch = tempfile::tempdir().ok()?;
        let base = crate::runtime::Runner::new(root.to_owned(), false).environment(granted).ok()?;
        probe(
            &dotnet,
            scratch.path(),
            &extraction_environment(base, scratch.path(), cfg!(windows)),
        )
    })?
    .err()?;
    let first = said
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("it exited with an error");
    Some(format!(
        "{} can't run NuGet in the environment .NET extraction gives it, so every restore fails: {first}",
        dotnet.display()
    ))
}

/// What `run` found for `dotnet` with the variables in `granted`, remembered for the life of the process: doctor asks
/// once per `dotnet` and grant, however many projections share them.
fn remembered(
    dotnet: &Path,
    mut granted: Vec<String>,
    run: impl FnOnce(&[String]) -> Option<Result<(), String>>,
) -> Option<Result<(), String>> {
    type Found = Mutex<HashMap<(PathBuf, Vec<String>), Option<Result<(), String>>>>;
    static FOUND: OnceLock<Found> = OnceLock::new();
    granted.sort();
    let key = (dotnet.to_owned(), granted);
    if let Some(found) = FOUND.get_or_init(Found::default).lock().expect("NuGet lock").get(&key) {
        return found.clone();
    }
    let found = run(&key.1);
    FOUND
        .get_or_init(Found::default)
        .lock()
        .expect("NuGet lock")
        .insert(key, found.clone());
    found
}

/// The environment .NET extraction runs `dotnet` with, from the runner's `base`: a private CLI home in `scratch`
/// unless granted, the SDK's first-run changes to the machine turned off, and on Windows the runner's stand-ins for the
/// user's data folders.
fn extraction_environment(mut environment: BTreeMap<String, String>, scratch: &Path, windows: bool) -> BTreeMap<String, String> {
    if windows {
        crate::runtime::stand_in_for_user_folders(scratch, &mut environment);
    }
    environment
        .entry("DOTNET_CLI_HOME".into())
        .or_insert_with(|| scratch.join("home").to_string_lossy().into_owned());
    for (name, value) in [("DOTNET_CLI_TELEMETRY_OPTOUT", "1"), ("DOTNET_NOLOGO", "1")]
        .into_iter()
        .chain(FIRST_RUN)
    {
        environment.insert(name.into(), value.into());
    }
    environment
}

/// Runs `dotnet nuget locals global-packages --list` in `directory`, away from any checkout so no `global.json` or
/// `nuget.config` of its own is in the way: `Ok` when it succeeds, `Err` with what it said when it fails, `None` when it
/// couldn't start or didn't finish in time.
fn probe(dotnet: &Path, directory: &Path, environment: &BTreeMap<String, String>) -> Option<Result<(), String>> {
    let mut child = Command::new(dotnet)
        .args(["nuget", "locals", "global-packages", "--list"])
        .current_dir(directory)
        .env_clear()
        .envs(environment)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < PROBE_TIMEOUT => std::thread::sleep(PROBE_POLL),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    if status.success() {
        return Some(Ok(()));
    }
    let mut said = String::new();
    child.stderr.take()?.read_to_string(&mut said).ok()?;
    child.stdout.take()?.read_to_string(&mut said).ok()?;
    Some(Err(said))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_probe_runs_with_the_environment_extraction_gives_dotnet() {
        let scratch = tempfile::tempdir().unwrap();
        let base = BTreeMap::from([("PATH".to_owned(), "/bin".to_owned())]);
        let environment = extraction_environment(base.clone(), scratch.path(), true);
        for (name, folder) in crate::runtime::WINDOWS_USER_FOLDERS {
            assert_eq!(environment[name], scratch.path().join(folder).to_string_lossy(), "{name}");
        }
        assert_eq!(environment["DOTNET_CLI_HOME"], scratch.path().join("home").to_string_lossy());
        for (name, value) in FIRST_RUN {
            assert_eq!(environment[name], value, "{name}");
        }
        // Off Windows there are no stand-ins, and a granted CLI home is kept.
        let mut granted = base;
        granted.insert("DOTNET_CLI_HOME".into(), "/cli".into());
        let elsewhere = extraction_environment(granted, scratch.path(), false);
        assert!(!elsewhere.contains_key("APPDATA"));
        assert_eq!(elsewhere["DOTNET_CLI_HOME"], "/cli");
    }

    /// Where `dotnet` is installed, NuGet works in the environment extraction gives it, on every operating system:
    /// on Windows only with the machine's locations and the user folders' stand-ins.
    #[test]
    fn nuget_works_in_the_extraction_environment() {
        let Some(dotnet) = crate::runtime::which("dotnet") else { return };
        let scratch = tempfile::tempdir().unwrap();
        let base = crate::runtime::Runner::new(scratch.path().to_owned(), false)
            .environment(&[])
            .unwrap();
        let environment = extraction_environment(base, scratch.path(), cfg!(windows));
        assert_eq!(probe(&dotnet, scratch.path(), &environment), Some(Ok(())));
    }
}
