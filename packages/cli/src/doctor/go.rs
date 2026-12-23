//! Whether the `go` a Go built-in runs is as new as the module needs. The built-ins run it with `GOTOOLCHAIN=local`,
//! so one older than the `go` line of the module's `go.mod` (or its workspace's `go.work`) fails every extraction with
//! "go.mod requires go >= …"; and offline, one granted `GOTOOLCHAIN=auto` can't download the toolchain it would switch
//! to. The rules are the extractor's own ([`go_toolchain`]): this reads the requirement without running the module's
//! Go, and asks the `go` the extractor would run (never one inside the checkout) only for its version, with
//! `GOTOOLCHAIN=local`, so asking downloads nothing.

use projections_extractor_catalog::candidacy::go_toolchain;
use serde_json::Value;
use std::{
    cmp::Ordering,
    collections::HashMap,
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, OnceLock},
};

/// The built-in extractors that run the module's `go` through the Go SDK module.
const BUILTINS: [&str; 2] = ["go-public-api", "go-request-flows"];

/// The variable that says whether Go may switch toolchains, and to what.
const TOOLCHAIN_VARIABLE: &str = "GOTOOLCHAIN";

/// The `GOTOOLCHAIN` that lets Go download the toolchain it switches to, alone (`auto`) or after a name (`go1.27+auto`).
const DOWNLOADS: &str = "auto";

/// Where a module cache keeps the toolchains Go downloaded as modules (`golang.org/toolchain`).
const TOOLCHAIN_MODULES: &str = "cache/download/golang.org/toolchain/@v";

/// The variables `go env GOVERSION` is asked with, beside `PATH`: those that locate the user's Go configuration.
const ASKED_WITH: [&str; 6] = ["HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "XDG_CONFIG_HOME", "SystemRoot"];

/// How a Go built-in's `go` gets to the toolchain the module asks for, by the `GOTOOLCHAIN` it runs with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Switching {
    /// Never: the built-ins' own `local`.
    Never,
    /// By downloading it, unless a module cache holds it: `auto`, or a name then `+auto`.
    Downloads,
}

/// Why the `go` that `definition` (a Go built-in's, of the project at `project` in the checkout at `root`) runs is
/// older than the module needs, naming the version and what to do.
pub(crate) fn need(root: &Path, project: &Path, definition: &Value) -> Option<String> {
    let variable = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let offline = crate::network::declared::offline_in(root);
    let caches = caches(super::toolchains::granted(definition, variable), variable);
    unmet(
        root,
        project,
        definition,
        super::toolchains::granted(definition, variable),
        offline,
        &caches,
        version,
    )
}

/// [`need`], with `granted` reading the extractor's environment, whether it runs `offline`, the module `caches` Go may
/// find a toolchain in, and `version` asking a `go` for its `go env GOVERSION`.
fn unmet(
    root: &Path,
    project: &Path,
    definition: &Value,
    granted: impl Fn(&str) -> Option<String>,
    offline: bool,
    caches: &[PathBuf],
    version: impl Fn(&Path) -> Option<String>,
) -> Option<String> {
    let inputs = &definition["inputs"];
    // A prebuilt helper runs Go as it finds it, not with the built-ins' environment.
    if !BUILTINS.contains(&definition["extractor"].as_str()?) || inputs.get("goHelperPath").is_some() {
        return None;
    }
    let module = project.join(inputs["module"].as_str().unwrap_or_default());
    let requirement = go_toolchain::requirement(project, &module)?;
    let switching = match granted(TOOLCHAIN_VARIABLE) {
        None => Switching::Never,
        Some(value) if value == go_toolchain::LOCAL => Switching::Never,
        Some(value) if value == DOWNLOADS || value.ends_with(&format!("+{DOWNLOADS}")) => Switching::Downloads,
        // A toolchain it names, or one it finds on PATH: what it runs isn't this `go`.
        Some(_) => return None,
    };
    let needed = match switching {
        Switching::Never => requirement.go.as_deref()?,
        Switching::Downloads if offline => requirement.newest()?,
        Switching::Downloads => return None,
    };
    let go = executable(root, inputs)?;
    let installed = go_toolchain::running(&version(&go)?)?;
    if go_toolchain::compare(&installed, needed) != Ordering::Less || (switching == Switching::Downloads && holds(caches, needed)) {
        return None;
    }
    let file = requirement.file.strip_prefix(project).unwrap_or(&requirement.file);
    let file = file.to_string_lossy().replace('\\', "/");
    let go = go.display();
    Some(match switching {
        Switching::Never => format!(
            "{file} requires Go {needed}, but {go} is Go {installed}, and the Go built-ins run it with GOTOOLCHAIN=local, so it never switches toolchains by itself: {}",
            go_toolchain::remedy(needed)
        ),
        Switching::Downloads => format!(
            "{file} asks for Go {needed}, but {go} is Go {installed}, and offline Go can't download go{needed}, which no module cache here holds: install Go {needed} and put it first on PATH or name it in inputs.goPath, or run without --offline so Go switches to it"
        ),
    })
}

/// The `go` that `inputs.goPath` names (default `go`), as the extractor resolves it; `None` when it isn't there, which
/// the missing-program check reports, or is the checkout's own, however it is reached (a relative path, an absolute one,
/// a `PATH` entry or a link into the checkout): doctor and explore run no repository code.
fn executable(root: &Path, inputs: &Value) -> Option<PathBuf> {
    let configured = inputs["goPath"].as_str().unwrap_or("go");
    let found = if configured.contains(['/', '\\']) {
        let path = Path::new(configured);
        (path.is_absolute() && path.is_file()).then(|| path.to_owned())?
    } else {
        crate::runtime::which_in(configured, &std::env::var_os("PATH")?)?
    };
    let checkout = root.canonicalize().ok()?;
    let resolved = found.canonicalize().ok()?;
    (!resolved.starts_with(&checkout)).then_some(found)
}

/// What `go env GOVERSION` reports for `go` (`go1.27.4`), asked away from any checkout with `GOTOOLCHAIN=local`, so it
/// never switches to (and downloads) another; `None` when it fails or runs past a few seconds. Remembered for the life of
/// the process.
fn version(go: &Path) -> Option<String> {
    type Reported = Mutex<HashMap<PathBuf, Option<String>>>;
    static REPORTED: OnceLock<Reported> = OnceLock::new();
    if let Some(reported) = REPORTED.get_or_init(Reported::default).lock().expect("Go version lock").get(go) {
        return reported.clone();
    }
    let reported = super::lookup::asked(
        Command::new(go)
            .args(["env", "GOVERSION"])
            .current_dir(std::env::temp_dir())
            .env_clear()
            .envs(
                std::iter::once("PATH")
                    .chain(ASKED_WITH)
                    .filter_map(|name| Some((name, std::env::var_os(name)?))),
            )
            .env(TOOLCHAIN_VARIABLE, go_toolchain::LOCAL)
            .env("GOWORK", "off"),
    );
    REPORTED
        .get_or_init(Reported::default)
        .lock()
        .expect("Go version lock")
        .insert(go.to_owned(), reported.clone());
    reported
}

/// The module caches a Go built-in's `go` may find a downloaded toolchain in: the one the definition grants
/// (`granted`), Projections' own, and the user's default one, which the built-ins give Projections' own what it holds
/// of the toolchain the module asks for. `variable` reads this process's environment.
fn caches(granted: impl Fn(&str) -> Option<String>, variable: impl Fn(&str) -> Option<String>) -> Vec<PathBuf> {
    let mut caches: Vec<PathBuf> = granted("GOMODCACHE").into_iter().map(PathBuf::from).collect();
    caches.extend(
        crate::cache::base()
            .ok()
            .map(|base| crate::toolchain_caches::GO_MODULES.path(&base)),
    );
    caches.extend(variable("GOMODCACHE").map(PathBuf::from));
    let gopath = variable("GOPATH")
        .and_then(|gopath| std::env::split_paths(&gopath).next())
        .or_else(|| variable(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(|home| Path::new(&home).join("go")));
    caches.extend(gopath.map(|gopath| gopath.join("pkg").join("mod")));
    caches
}

/// Whether one of `caches` holds toolchain `version` for some platform, as Go downloaded it.
fn holds(caches: &[PathBuf], version: &str) -> bool {
    let prefix = format!("v0.0.1-go{version}.");
    caches.iter().any(|cache| {
        std::fs::read_dir(cache.join(TOOLCHAIN_MODULES))
            .into_iter()
            .flatten()
            .flatten()
            .any(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.starts_with(&prefix) && name.ends_with(".zip")
            })
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use std::path::{Path, PathBuf};

    /// A checkout holding a module whose `go.mod` says `go`, and a `go` outside it.
    fn checkout(go_mod: &str) -> (tempfile::TempDir, tempfile::TempDir, PathBuf) {
        let checkout = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(checkout.path().join("server")).unwrap();
        std::fs::write(checkout.path().join("server/go.mod"), go_mod).unwrap();
        let tools = tempfile::tempdir().unwrap();
        let go = tools.path().join("go");
        std::fs::write(&go, "").unwrap();
        (checkout, tools, go)
    }

    fn unmet(root: &Path, definition: &serde_json::Value, granted: &[(&str, &str)], offline: bool, caches: &[PathBuf]) -> Option<String> {
        let granted = |name: &str| granted.iter().find(|(key, _)| *key == name).map(|(_, value)| (*value).to_owned());
        super::unmet(root, root, definition, granted, offline, caches, |_| Some("go1.27.4".to_owned()))
    }

    #[test]
    fn a_go_older_than_the_module_requires_is_an_install_need_naming_both_fixes() {
        let (root, _tools, go) = checkout("module example.com/server\n\ngo 1.27.5\n");
        let api = json!({"extractor": "go-public-api", "inputs": {"module": "server", "goPath": go.display().to_string()}});
        let found = unmet(root.path(), &api, &[], false, &[]).unwrap();
        assert!(
            found.starts_with(&format!("server/go.mod requires Go 1.27.5, but {} is Go 1.27.4", go.display())),
            "{found}"
        );
        assert!(
            found.contains("install Go 1.27.5 and put it first on PATH or name it in inputs.goPath"),
            "{found}"
        );
        assert!(
            found.contains("set GOTOOLCHAIN=auto and grant it through execution.environment"),
            "{found}"
        );
        // go-request-flows runs the same go; a granted GOTOOLCHAIN=local changes nothing.
        let flows = json!({"extractor": "go-request-flows", "inputs": {"module": "server", "goPath": go.display().to_string()}});
        assert_eq!(unmet(root.path(), &flows, &[("GOTOOLCHAIN", "local")], false, &[]), Some(found));
        // A go as new as the go line needs nothing, whatever the toolchain line prefers.
        std::fs::write(root.path().join("server/go.mod"), "module m\n\ngo 1.27.4\n\ntoolchain go1.28.0\n").unwrap();
        assert_eq!(unmet(root.path(), &api, &[], false, &[]), None);
    }

    #[test]
    fn a_go_allowed_to_switch_needs_an_install_only_offline_without_the_toolchain_cached() {
        let (root, _tools, go) = checkout("module m\n\ngo 1.27.5\n\ntoolchain go1.28.1\n");
        let api = json!({"extractor": "go-public-api", "inputs": {"module": "server", "goPath": go.display().to_string()}});
        let auto = [("GOTOOLCHAIN", "auto")];
        // Online, Go downloads it: the network need says so.
        assert_eq!(unmet(root.path(), &api, &auto, false, &[]), None);
        let found = unmet(root.path(), &api, &auto, true, &[]).unwrap();
        assert!(found.starts_with("server/go.mod asks for Go 1.28.1"), "{found}");
        assert!(found.contains("offline Go can't download go1.28.1"), "{found}");
        assert!(found.contains("run without --offline"), "{found}");
        assert!(unmet(root.path(), &api, &[("GOTOOLCHAIN", "go1.27.4+auto")], true, &[]).is_some());
        // A module cache that holds it serves it offline.
        let cache = tempfile::tempdir().unwrap();
        let toolchains = cache.path().join(super::TOOLCHAIN_MODULES);
        std::fs::create_dir_all(&toolchains).unwrap();
        std::fs::write(toolchains.join("v0.0.1-go1.28.1.linux-amd64.zip"), "").unwrap();
        assert_eq!(unmet(root.path(), &api, &auto, true, &[cache.path().to_owned()]), None);
        // A toolchain named outright isn't this go.
        assert_eq!(unmet(root.path(), &api, &[("GOTOOLCHAIN", "go1.28.1")], true, &[]), None);
    }

    #[test]
    fn nothing_is_asked_of_a_go_in_the_checkout_or_a_prebuilt_helper() {
        let (root, _tools, go) = checkout("module m\n\ngo 1.27.5\n");
        let asked = std::cell::Cell::new(false);
        let version = |_: &Path| {
            asked.set(true);
            Some("go1.27.4".to_owned())
        };
        std::fs::write(root.path().join("go"), "").unwrap();
        let owned = root.path().join("go").display().to_string();
        for inputs in [
            json!({"module": "server", "goPath": "./go"}),
            json!({"module": "server", "goPath": owned}),
            json!({"module": "server", "goPath": go.display().to_string(), "goHelperPath": "/opt/helper"}),
        ] {
            let api = json!({"extractor": "go-public-api", "inputs": inputs});
            assert_eq!(super::unmet(root.path(), root.path(), &api, |_| None, false, &[], version), None);
        }
        assert!(!asked.get());
        // Other extractors need nothing.
        let deps = json!({"extractor": "go-dependencies", "inputs": {"module": "server", "goPath": go.display().to_string()}});
        assert_eq!(super::unmet(root.path(), root.path(), &deps, |_| None, false, &[], version), None);
        assert!(!asked.get());
    }
}
