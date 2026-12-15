//! The repository's own `dotnet`, and the environment .NET extraction runs it
//! with: shared by the helper-based extractors and `nuget-dependencies`'
//! restores.

use anyhow::{Context as _, Result};
use projections_extractor_sdk::{Context, execute, input, path, strings};
use std::collections::BTreeMap;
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
        let configured = input(cx.definition(), "dotnet", Some("dotnet"))?;
        Ok(if configured.contains(['/', '\\']) && !Path::new(configured).is_absolute() {
            path(cx.root(), configured, false, false)?.to_string_lossy().into_owned()
        } else {
            configured.to_owned()
        })
    }

    /// The configured `dotnet` with a private CLI home under `scratch` (unless
    /// the definition grants `DOTNET_CLI_HOME`), no telemetry, logo, node reuse
    /// or first-run changes to the machine ([`FIRST_RUN`]), the `DOTNET_ROOT` of
    /// an absolute executable, and a NuGet scratch folder shared by the user's
    /// extractions ([`nuget_scratch`]).
    pub fn new(cx: &Context, scratch: &Path) -> Result<Self> {
        let executable = Self::executable(cx)?;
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
        if let Some(scratch) = nuget_scratch(cx) {
            env.insert("NUGET_SCRATCH".into(), scratch.to_string_lossy().into_owned());
        }
        Ok(Self { executable, env, granted })
    }

    /// Restores of the project in `directory` use the granted `NUGET_PACKAGES`,
    /// else the folder [`packages`] chooses, and share NuGet's locks with every
    /// other extraction using it ([`nuget_scratch`]).
    pub fn use_packages(&mut self, cx: &Context, directory: &Path, scratch: &Path) -> Result<()> {
        let packages = match self.granted.get("NUGET_PACKAGES") {
            Some(packages) => Some(PathBuf::from(packages)),
            None => packages(cx, directory, &self.executable, &self.env, scratch)?,
        };
        if let Some(packages) = packages {
            // Without a home for the shared scratch folder, an explicit packages folder, which other extractions may
            // share, keeps it, so they still see each other's locks. A private one has nothing to share.
            if !self.env.contains_key("NUGET_SCRATCH") && !scratch_granted(cx) && !packages.starts_with(scratch) {
                self.env.insert(
                    "NUGET_SCRATCH".into(),
                    packages.join(".projections-scratch").to_string_lossy().into_owned(),
                );
            }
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
        let mut argv = vec![self.executable.clone()];
        argv.extend(args);
        execute(cx, cwd, argv, stdin, self.env.clone(), true).map_err(|error| sdk_not_found(unavailable(error, &self.executable)))
    }
}

/// The NuGet global packages folder for application restores, unless NuGet should
/// choose it itself (`None`). The repository's own NuGet configuration wins: when a
/// `nuget.config` above the project sets `globalPackagesFolder`, nothing is set, so
/// NuGet uses it. Otherwise restores reuse the user's folder, as the user's own
/// builds do: `NUGET_PACKAGES`, else `.nuget/packages` under the NuGet home
/// (`DOTNET_CLI_HOME`, else `HOME`/`USERPROFILE`). A project's `RestorePackagesPath`
/// still overrides any of these. Without any home, restores use a private folder.
fn packages(cx: &Context, directory: &Path, executable: &str, env: &BTreeMap<String, String>, scratch: &Path) -> Result<Option<PathBuf>> {
    let user = cx.environment(&["NUGET_PACKAGES".into()]);
    // NuGet itself lets NUGET_PACKAGES override configuration.
    if let Some(packages) = user.get("NUGET_PACKAGES").filter(|value| !value.is_empty()) {
        return Ok(Some(PathBuf::from(packages)));
    }
    if repository_packages(cx, directory, executable, env)? {
        return Ok(None);
    }
    Ok(Some(match nuget_home(cx) {
        Some(home) => home.join("packages"),
        None => scratch.join("packages"),
    }))
}

/// The user's NuGet home (`.nuget` under `DOTNET_CLI_HOME`, else `HOME` or
/// `USERPROFILE`), when the definition grants one.
fn nuget_home(cx: &Context) -> Option<PathBuf> {
    let user = cx.environment(&["DOTNET_CLI_HOME".into(), "HOME".into(), "USERPROFILE".into()]);
    let set = |name: &str| user.get(name).filter(|value| !value.is_empty());
    let home = set("DOTNET_CLI_HOME").or_else(|| if cfg!(windows) { set("USERPROFILE") } else { set("HOME") })?;
    Some(Path::new(home).join(".nuget"))
}

/// NuGet's scratch folder (`NUGET_SCRATCH`) for every extraction this user runs,
/// unless the definition grants one. NuGet keeps its cross-process locks there
/// (`lock/`), and they are what make concurrent restores sharing one packages
/// folder take turns extracting a package. Its default is under the temporary
/// directory (or, on Linux, the NuGet home under `DOTNET_CLI_HOME`), both private
/// to each extraction, so parallel extractions (a sweep's) would never see each
/// other's locks and would delete each other's half-extracted packages. Without a
/// home, [`Dotnet::use_packages`] puts it in an explicit packages folder.
fn nuget_scratch(cx: &Context) -> Option<PathBuf> {
    if scratch_granted(cx) {
        return None;
    }
    Some(nuget_home(cx)?.join("projections-scratch"))
}

/// Whether the definition grants a `NUGET_SCRATCH`, which then applies as it is.
fn scratch_granted(cx: &Context) -> bool {
    cx.environment(&["NUGET_SCRATCH".into()])
        .get("NUGET_SCRATCH")
        .is_some_and(|value| !value.is_empty())
}

/// Asks NuGet, from the project directory and without user-level configuration,
/// whether the repository's configuration sets `globalPackagesFolder`; NuGet applies
/// its own rules for `nuget.config` discovery, `<clear />` and relative paths.
fn repository_packages(cx: &Context, directory: &Path, executable: &str, env: &BTreeMap<String, String>) -> Result<bool> {
    let output = execute(
        cx,
        directory,
        vec![
            executable.into(),
            "nuget".into(),
            "locals".into(),
            "global-packages".into(),
            "--list".into(),
        ],
        None,
        env.clone(),
        true,
    )
    .map_err(|error| sdk_not_found(unavailable(error, executable)))?;
    let folder = output
        .lines()
        .find_map(|line| line.trim().strip_prefix("global-packages:"))
        .map(|folder| PathBuf::from(folder.trim().trim_end_matches(['/', '\\'])))
        .context("`dotnet nuget locals global-packages --list` did not report a folder")?;
    let home = env
        .get("DOTNET_CLI_HOME")
        .context("DOTNET_CLI_HOME is always set for .NET extraction")?;
    Ok(folder != Path::new(home).join(".nuget").join("packages"))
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
    error.context(match requested {
        Some(version) => format!(
            "A compatible .NET SDK was not found: the repository's global.json requests SDK {version}. Install it where extraction runs (for example with actions/setup-dotnet and global-json-file), or set inputs.dotnet to a dotnet that has it"
        ),
        None => "A compatible .NET SDK was not found. Install the repository's .NET SDK where extraction runs (for example with actions/setup-dotnet), or set inputs.dotnet to a dotnet that has it".to_owned(),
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
        error.context(format!(
            ".NET extraction requires the repository's .NET SDK (8.0 or newer); `{executable}` could not be run. Install it in CI (for example with actions/setup-dotnet) or set inputs.dotnet to its executable"
        ))
    } else {
        error
    }
}
