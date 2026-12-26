//! The repository's own `dotnet`, and the environment .NET extraction runs it
//! with: shared by the helper-based extractors and `nuget-dependencies`'
//! restores.

use crate::failure::failing;
use anyhow::{Context as _, Result};
use projections_extractor_sdk::{Context, Diagnostic, Failed, fail, input, path, strings, text};
use std::collections::BTreeMap;
use std::fmt;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The SDK's first-run steps that would change the user's machine, turned off for
/// every `dotnet` an extraction runs. The SDK keeps its first-run sentinels in the
/// CLI home, and each extraction has a private one, so without these every
/// extraction would run them again.
pub const FIRST_RUN: [(&str, &str); 3] = [
    // Adds the CLI home's `.dotnet/tools` to the persistent user PATH (on Windows,
    // HKCU\Environment): one more entry, to a deleted directory, per extraction.
    ("DOTNET_ADD_GLOBAL_TOOLS_TO_PATH", "false"),
    // Creates the ASP.NET Core HTTPS development certificate in the user's
    // certificate store when it has none.
    ("DOTNET_GENERATE_ASPNET_CERTIFICATE", "false"),
    // Checks, and repairs from the network, the workloads of earlier SDK feature
    // bands, outside CI.
    ("DOTNET_SKIP_WORKLOAD_INTEGRITY_CHECK", "true"),
];

/// The failure of an `inputs.dotnet` that isn't a `dotnet` to run, for `error`: how a value given by hand fails too.
pub fn invalid_dotnet(error: anyhow::Error) -> anyhow::Error {
    failing(
        "inputs.dotnet isn't a dotnet to run: set it to its executable, or leave it out to use dotnet on PATH",
        None,
        error,
    )
}

/// The `dotnet` an extraction runs and the environment it runs it with.
pub struct Dotnet {
    pub executable: String,
    pub env: BTreeMap<String, String>,
    /// The variables the definition grants (`execution.environment`) that this process received.
    granted: BTreeMap<String, String>,
}

impl Dotnet {
    /// `inputs.dotnet` (default `dotnet` on `PATH`); a relative path with a
    /// separator is the revision's own file.
    pub fn executable(cx: &Context) -> Result<String> {
        Self::resolve(cx, input(cx.definition(), "dotnet", Some("dotnet")).map_err(invalid_dotnet)?)
    }

    /// The `dotnet` `configured` names (as `inputs.dotnet` does, and checked as it is), for the revision `cx` examines:
    /// one written with a separator and not absolute is a path in the checkout.
    pub fn resolve(cx: &Context, configured: &str) -> Result<String> {
        text(&serde_json::json!(configured), "inputs.dotnet").map_err(invalid_dotnet)?;
        Ok(if configured.contains(['/', '\\']) && !Path::new(configured).is_absolute() {
            path(cx.root(), configured, false, false)
                .map_err(invalid_dotnet)?
                .to_string_lossy()
                .into_owned()
        } else {
            configured.to_owned()
        })
    }

    /// The configured `dotnet` with a private CLI home under `scratch` (unless
    /// the definition grants `DOTNET_CLI_HOME`), no telemetry, logo, node reuse
    /// or first-run changes to the machine ([`FIRST_RUN`]), the `DOTNET_ROOT` of
    /// an absolute executable. [`Dotnet::use_packages`] gives restores NuGet's
    /// scratch folder.
    pub fn new(cx: &Context, scratch: &Path) -> Result<Self> {
        Self::with_executable(cx, scratch, Self::executable(cx)?)
    }

    /// [`Dotnet::new`] with the `executable` given ([`Dotnet::resolve`]d) rather than the definition's.
    pub fn with_executable(cx: &Context, scratch: &Path, executable: String) -> Result<Self> {
        let mut env = BTreeMap::from([
            ("DOTNET_CLI_TELEMETRY_OPTOUT".into(), "1".into()),
            ("DOTNET_NOLOGO".into(), "1".into()),
            ("MSBUILDDISABLENODEREUSE".into(), "1".into()),
            ("DOTNET_CLI_HOME".into(), scratch.join("home").to_string_lossy().into_owned()),
        ]);
        let forwarded = cx.environment(&["SystemRoot".into(), "DOTNET_ROOT".into()]);
        for name in ["SystemRoot", "DOTNET_ROOT"] {
            if let Some(value) = forwarded.get(name) {
                env.insert(name.into(), value.clone());
            }
        }
        let names = cx.definition()["execution"]
            .get("environment")
            .map(|v| strings(v, "execution.environment"))
            .transpose()?
            .unwrap_or_default();
        let granted = cx.environment(&names);
        for (name, value) in FIRST_RUN {
            // And every spelling of it the definition grants: Windows' environment ignores case, so a granted
            // `dotnet_add_global_tools_to_path` would otherwise reach dotnet in its place.
            let spellings = granted.keys().filter(|granted| granted.eq_ignore_ascii_case(name)).cloned();
            env.extend(std::iter::once(name.to_owned()).chain(spellings).map(|key| (key, value.to_owned())));
        }
        if let Some(value) = granted.get("DOTNET_CLI_HOME") {
            env.insert("DOTNET_CLI_HOME".into(), value.clone());
        }
        if Path::new(&executable).is_absolute() {
            env.insert(
                "DOTNET_ROOT".into(),
                Path::new(&executable).parent().unwrap().to_string_lossy().into_owned(),
            );
        }
        Ok(Self { executable, env, granted })
    }

    /// Restores of the project in `directory` use the granted `NUGET_PACKAGES`,
    /// else the folder [`packages`] chooses, with an HTTP cache of its own
    /// ([`HTTP_CACHE`]), and share NuGet's locks for both with every other
    /// extraction using that folder ([`SCRATCH`]).
    pub fn use_packages(&mut self, cx: &Context, directory: &Path, scratch: &Path) -> Result<()> {
        // Each project chooses its own folders: an earlier project's NUGET_PACKAGES would hide this one's nuget.config
        // from the probe, and its scratch folder would lock another folder. A granted variable is the definition's,
        // never in this environment.
        for derived in ["NUGET_PACKAGES", "NUGET_SCRATCH", "NUGET_HTTP_CACHE_PATH"] {
            self.env.remove(derived);
        }
        let (packages, set) = match self.granted.get("NUGET_PACKAGES").filter(|packages| !packages.is_empty()) {
            Some(packages) => (PathBuf::from(packages), true),
            None => packages(cx, directory, &self.executable, &self.env, scratch)?,
        };
        // A folder this extraction can't write, such as one in a read-only cache prepared beforehand, can't hold the lock
        // files NuGet writes even to read it, or an HTTP cache: NuGet keeps its own default for it then. In a packages
        // folder that doesn't exist yet NuGet makes them. Only a folder extraction chooses, not one the definition
        // grants, is tried.
        let private = packages.starts_with(scratch);
        let usable = |folder: &Path| private || !packages.is_dir() || can_write(folder);
        let (locks, http_cache) = (packages.join(SCRATCH), packages.join(HTTP_CACHE));
        // NuGet's locks for a packages folder are in the scratch folder inside it, whoever restores into it, the .NET
        // SDK's extractors too. A private folder has nothing to share; a granted NUGET_SCRATCH applies as it is.
        let shared_locks = granted(cx, "NUGET_SCRATCH") || private || usable(&locks);
        if !granted(cx, "NUGET_SCRATCH") && !private && shared_locks {
            self.env.insert("NUGET_SCRATCH".into(), locks.to_string_lossy().into_owned());
        }
        // NuGet's HTTP cache, which those locks cover too, goes with the packages folder: by default it is the user's
        // own on Windows, which extractions restoring into other folders, under other locks, would share. Without shared
        // locks it stays NuGet's own, since restores sharing it then would write it under locks of their own.
        if !granted(cx, "NUGET_HTTP_CACHE_PATH") && shared_locks && usable(&http_cache) {
            self.env
                .insert("NUGET_HTTP_CACHE_PATH".into(), http_cache.to_string_lossy().into_owned());
        }
        if set {
            self.env.insert("NUGET_PACKAGES".into(), packages.to_string_lossy().into_owned());
        }
        Ok(())
    }

    /// Runs `dotnet` with `args` in `cwd` (it requires trust), reporting a
    /// missing `dotnet` or SDK as the requirement it is, and a failed build or
    /// restore by its errors first.
    pub fn run(&self, cx: &Context, cwd: &Path, args: Vec<String>, stdin: Option<&str>) -> Result<String> {
        // A failed build or restore says first which errors it had, however many warnings followed them.
        let builds = matches!(args.first().map(String::as_str), Some("build" | "restore" | "publish" | "msbuild"));
        self.run_unabridged(cx, cwd, args, stdin)
            .map_err(|error| if builds { crate::abridged(error) } else { error })
    }

    /// [`Dotnet::run`] keeping all a failed command said ([`crate::said_in_full`]),
    /// for a caller that tells why it failed before [`crate::abridged`] reports it.
    pub fn run_unabridged(&self, cx: &Context, cwd: &Path, args: Vec<String>, stdin: Option<&str>) -> Result<String> {
        let command = cx.tool(&self.executable).args(args).dir(cwd).envs(self.env.clone());
        let command = match stdin {
            Some(stdin) => command.stdin(stdin),
            None => command,
        };
        command
            .run()
            .map(|output| output.stdout)
            .map_err(|error| sdk_not_found(unavailable(error, &self.executable)))
    }
}

/// The NuGet global packages folder for application restores, unless NuGet should
/// choose it itself (`None`). The repository's own NuGet configuration wins: when a
/// `nuget.config` above the project sets `globalPackagesFolder`, nothing is set, so
/// NuGet uses it. Otherwise restores reuse the user's folder, as the user's own
/// builds do: `NUGET_PACKAGES`, else `.nuget/packages` under the NuGet home
/// (`DOTNET_CLI_HOME`, else `HOME`/`USERPROFILE`). A project's `RestorePackagesPath`
/// still overrides any of these. Without any home, restores use a private folder.
fn packages(cx: &Context, directory: &Path, executable: &str, env: &BTreeMap<String, String>, scratch: &Path) -> Result<(PathBuf, bool)> {
    let user = cx.environment(&["NUGET_PACKAGES".into()]);
    // NuGet itself lets NUGET_PACKAGES override configuration.
    if let Some(packages) = user.get("NUGET_PACKAGES").filter(|value| !value.is_empty()) {
        return Ok((PathBuf::from(packages), true));
    }
    if let Some(configured) = repository_packages(cx, directory, executable, env)? {
        return Ok((configured, false));
    }
    Ok((
        match nuget_home(cx) {
            Some(home) => home.join("packages"),
            None => scratch.join("packages"),
        },
        true,
    ))
}

/// The user's NuGet home (`.nuget` under `DOTNET_CLI_HOME`, else `HOME` or
/// `USERPROFILE`), when the definition grants one.
fn nuget_home(cx: &Context) -> Option<PathBuf> {
    let user = cx.environment(&["DOTNET_CLI_HOME".into(), "HOME".into(), "USERPROFILE".into()]);
    let set = |name: &str| user.get(name).filter(|value| !value.is_empty());
    let home = set("DOTNET_CLI_HOME").or_else(|| if cfg!(windows) { set("USERPROFILE") } else { set("HOME") })?;
    Some(Path::new(home).join(".nuget"))
}

/// NuGet's scratch folder (`NUGET_SCRATCH`) for restores into a packages folder,
/// inside it, unless the definition grants one. NuGet keeps its cross-process
/// locks there (`lock/`), and they are what make concurrent restores sharing one
/// packages folder take turns extracting a package. Its default is under the
/// temporary directory (or, on Linux, the NuGet home under `DOTNET_CLI_HOME`),
/// both private to each extraction, so parallel extractions (a sweep's) would
/// never see each other's locks and would delete each other's half-extracted
/// packages. Keyed by the folder alone, every extraction using it, with a home
/// or without, in Rust or in the .NET SDK, takes the same locks. No package ID
/// can name it.
pub(crate) const SCRATCH: &str = ".projections-scratch";

/// NuGet's HTTP cache (`NUGET_HTTP_CACHE_PATH`) for restores into a packages
/// folder, inside it, unless the definition grants one: the lock folder
/// ([`SCRATCH`]) is the packages folder's, so the HTTP cache its locks cover is
/// too. No package ID can name it.
pub(crate) const HTTP_CACHE: &str = ".projections-http-cache";

/// Whether this extraction can write in the folder `path`, making it if it must: a file it makes there and removes at
/// once says so, since a folder an earlier extraction made can be on what is now a read-only mount.
fn can_write(path: &Path) -> bool {
    static PROBES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    if std::fs::create_dir_all(path).is_err() {
        return false;
    }
    // Another process's probe can have the same name (one in another container, with the same process ID): another name
    // is tried then, since a name taken says nothing about writing.
    for _ in 0..MAX_WRITE_PROBES {
        let probe = path.join(format!(
            "{WRITE_PROBE}{}-{}",
            std::process::id(),
            PROBES.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        match std::fs::File::create_new(&probe) {
            Ok(_) => return std::fs::remove_file(&probe).is_ok(),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(_) => return false,
        }
    }
    false
}

/// How many names [`can_write`] tries before it takes a folder whose every name is taken as one it can't write.
const MAX_WRITE_PROBES: usize = 16;

/// The start of the name of the file [`can_write`] makes and removes.
const WRITE_PROBE: &str = ".projections-write-probe-";

/// Whether the definition grants the variable `name`, which then applies as it is.
fn granted(cx: &Context, name: &str) -> bool {
    cx.environment(&[name.into()]).get(name).is_some_and(|value| !value.is_empty())
}

/// Asks NuGet, from the project directory and without user-level configuration,
/// which `globalPackagesFolder` the repository's configuration sets, if any; NuGet
/// applies its own rules for `nuget.config` discovery, `<clear />` and relative paths.
fn repository_packages(cx: &Context, directory: &Path, executable: &str, env: &BTreeMap<String, String>) -> Result<Option<PathBuf>> {
    let output = cx
        .tool(executable)
        .args(["nuget", "locals", "global-packages", "--list"])
        .dir(directory)
        .envs(env.clone())
        .purpose("Finding the repository's NuGet packages folder")
        .run()
        .map(|output| output.stdout)
        .map_err(|error| sdk_not_found(unavailable(error, executable)))?;
    let folder = reported_folder(&output).context("`dotnet nuget locals global-packages --list` did not report a folder")?;
    let home = env
        .get("DOTNET_CLI_HOME")
        .context("DOTNET_CLI_HOME is always set for .NET extraction")?;
    Ok((folder != Path::new(home).join(".nuget").join("packages")).then_some(folder))
}

/// The global packages folder `dotnet nuget locals global-packages --list` reports in `output`, as it reports it: a
/// root such as `/` or `D:\\` keeps its separator, so the folders inside it stay inside it.
pub(crate) fn reported_folder(output: &str) -> Option<PathBuf> {
    output
        .lines()
        .find_map(|line| line.trim().strip_prefix("global-packages:"))
        .map(|folder| PathBuf::from(folder.trim()))
}

/// Leads a failure of `dotnet` to find the SDK the repository selects (its
/// `global.json`) with that, rather than leaving it among the advice and links
/// dotnet writes, whose order differs between commands and versions.
pub(crate) fn sdk_not_found(error: anyhow::Error) -> anyhow::Error {
    let said = format!("{error:#}");
    if !said.contains("A compatible .NET SDK was not found") {
        return error;
    }
    let requested = said
        .lines()
        .find_map(|line| line.trim().strip_prefix("Requested SDK version:"))
        .map(str::trim)
        .filter(|version| !version.is_empty());
    error.context(Requirement {
        summary: SDK_NOT_FOUND,
        message: match requested {
            Some(version) => format!(
                "A compatible .NET SDK was not found: the repository's global.json requests SDK {version}. Install it where extraction runs (for example with actions/setup-dotnet and global-json-file), or set inputs.dotnet to a dotnet that has it"
            ),
            None => "A compatible .NET SDK was not found. Install the repository's .NET SDK where extraction runs (for example with actions/setup-dotnet), or set inputs.dotnet to a dotnet that has it".to_owned(),
        },
    })
}

/// Replaces a failure to start `dotnet` with the explicit runtime requirement.
pub(crate) fn unavailable(error: anyhow::Error, executable: &str) -> anyhow::Error {
    let missing = error.chain().any(|cause| {
        cause
            .downcast_ref::<std::io::Error>()
            .is_some_and(|e| matches!(e.kind(), ErrorKind::NotFound | ErrorKind::PermissionDenied))
    });
    if missing {
        error.context(Requirement {
            summary: DOTNET_MISSING,
            message: format!(
                ".NET extraction requires the repository's .NET SDK (8.0 or newer); `{executable}` could not be run. Install it in CI (for example with actions/setup-dotnet) or set inputs.dotnet to its executable"
            ),
        })
    } else {
        error
    }
}

/// The summary of a `dotnet` that can't be run.
pub(crate) const DOTNET_MISSING: &str =
    "The repository's .NET SDK (8.0 or newer) can't be run: install it where extraction runs, or set inputs.dotnet to its executable";

/// The summary of a `dotnet` without the SDK the repository selects.
pub(crate) const SDK_NOT_FOUND: &str =
    "The .NET SDK the repository selects isn't installed: install it where extraction runs, or set inputs.dotnet to a dotnet that has it";

/// A requirement of .NET extraction's that this machine doesn't meet ([`unavailable`], [`sdk_not_found`]), as context
/// on the error that says so: it reads as its message, and [`reported`] reports it for its summary.
#[derive(Debug)]
struct Requirement {
    summary: &'static str,
    message: String,
}

impl fmt::Display for Requirement {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

/// `error`, reported as the requirement of .NET extraction's it says this machine doesn't meet (a `dotnet` that can't
/// be run, or without the SDK the repository selects), when it says one and holds no failure of its own: the
/// requirement's summary, with the error as its first error's message.
pub fn reported(error: anyhow::Error) -> anyhow::Error {
    if error.downcast_ref::<Failed>().is_some() || error.chain().any(|cause| cause.is::<Failed>()) {
        return error;
    }
    match error.downcast_ref::<Requirement>() {
        Some(requirement) => fail(requirement.summary, Some(Diagnostic::new(format!("{error:#}")))),
        None => error,
    }
}
