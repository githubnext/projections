//! The .NET SDK a project's `global.json` pins, and whether the `dotnet` a .NET
//! extractor runs has an SDK it accepts: without one, every .NET extraction
//! fails with "A compatible .NET SDK was not found". And, for a project whose
//! build runs the application it builds (to generate an OpenAPI document),
//! whether it has the target framework's runtime, which a later SDK lacks.

use serde_json::Value;
use std::{
    cmp::Ordering,
    collections::HashMap,
    path::{Path, PathBuf},
    process::Command,
    sync::{Mutex, OnceLock},
};

pub(crate) mod msbuild;
mod nuget;
mod runtime;

pub(crate) use nuget::need as nuget_need;
pub(crate) use runtime::{checks_its_own_dotnet, reads_no_csharp, runtime_need};

/// The built-in extractors that run `dotnet`.
pub(crate) const BUILTINS: [&str; 4] = ["dotnet-di", "dotnet-public-api", "efcore-schema", "nuget-dependencies"];

/// An SDK version, `major.minor.<feature band><patch>[-prerelease]` (`10.0.104` is band 1, patch 4).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Version {
    major: u64,
    minor: u64,
    patch: u64,
    /// Dot-separated prerelease identifiers, numeric ones as numbers; empty for a release.
    prerelease: Vec<Result<u64, String>>,
}

impl Version {
    fn parse(text: &str) -> Option<Self> {
        let (numbers, prerelease) = text.trim().split_once('-').map_or((text.trim(), None), |(n, p)| (n, Some(p)));
        let numbers = numbers.split_once('+').map_or(numbers, |(numbers, _)| numbers);
        let mut parts = numbers.split('.').map(|part| part.parse::<u64>().ok());
        let (major, minor, patch) = (parts.next()??, parts.next()??, parts.next()??);
        if parts.next().is_some() {
            return None;
        }
        let prerelease = prerelease
            .map(|text| text.split_once('+').map_or(text, |(text, _)| text))
            .into_iter()
            .flat_map(|text| text.split('.'))
            .map(|part| part.parse::<u64>().map_err(|_| part.to_owned()))
            .collect();
        Some(Self {
            major,
            minor,
            patch,
            prerelease,
        })
    }

    fn band(&self) -> u64 {
        self.patch / 100
    }
}

impl Ord for Version {
    /// SemVer precedence: a release after its prereleases, numeric identifiers before others.
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.prerelease.is_empty(), other.prerelease.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => self.prerelease.cmp(&other.prerelease),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// The `sdk` a `global.json` pins.
#[derive(Debug)]
struct Pin {
    file: PathBuf,
    version: Version,
    written: String,
    roll_forward: String,
    allow_prerelease: bool,
    /// `sdk.paths`, where the resolver looks for SDKs instead of beside `dotnet` (`$host$`).
    paths: Option<Vec<String>>,
}

impl Pin {
    /// The nearest `global.json` at or above `directory`, as the SDK resolver finds it, when it pins a version with a
    /// roll-forward policy this understands.
    fn find(directory: &Path) -> Option<Self> {
        let file = directory
            .ancestors()
            .map(|directory| directory.join("global.json"))
            .find(|file| file.is_file())?;
        let text = std::fs::read_to_string(&file).ok()?;
        Self::read(file, &crate::explore::jsonc(&text)?)
    }

    fn read(file: PathBuf, json: &Value) -> Option<Self> {
        let sdk = &json["sdk"];
        let written = sdk["version"].as_str()?.to_owned();
        // Without a policy, a pinned version rolls forward to later patches only.
        let roll_forward = sdk["rollForward"].as_str().unwrap_or("patch").to_owned();
        let known = [
            "disable",
            "patch",
            "latestPatch",
            "feature",
            "latestFeature",
            "minor",
            "latestMinor",
            "major",
            "latestMajor",
        ];
        if !known.contains(&roll_forward.as_str()) {
            return None;
        }
        let paths = sdk["paths"]
            .as_array()
            .map(|paths| paths.iter().filter_map(Value::as_str).map(str::to_owned).collect());
        Some(Self {
            file,
            version: Version::parse(&written)?,
            written,
            roll_forward,
            // Outside Visual Studio, the resolver considers prereleases unless told not to.
            allow_prerelease: sdk["allowPrerelease"].as_bool().unwrap_or(true),
            paths,
        })
    }

    /// Whether the resolver would choose the installed SDK `version`.
    fn accepts(&self, version: &Version) -> bool {
        let wanted = &self.version;
        if !self.allow_prerelease && !version.prerelease.is_empty() {
            return false;
        }
        let same = match self.roll_forward.as_str() {
            "disable" => return version == wanted,
            "patch" | "latestPatch" => version.major == wanted.major && version.minor == wanted.minor && version.band() == wanted.band(),
            "feature" | "latestFeature" => version.major == wanted.major && version.minor == wanted.minor,
            "minor" | "latestMinor" => version.major == wanted.major,
            _ => true,
        };
        same && version >= wanted
    }

    /// The SDKs the policy accepts, in words.
    fn accepted(&self) -> String {
        let Version { major, minor, .. } = self.version;
        let written = &self.written;
        match self.roll_forward.as_str() {
            "disable" => format!("exactly {written}"),
            "patch" | "latestPatch" => format!("{written} or a later {major}.{minor}.{}xx patch", self.version.band()),
            "feature" | "latestFeature" => format!("{written} or a later {major}.{minor} SDK"),
            "minor" | "latestMinor" => format!("{written} or a later {major}.x SDK"),
            _ => format!("{written} or later"),
        }
    }
}

/// The SDK versions `dotnet --list-sdks` reports, or `None` when it can't tell: it fails or runs past a few seconds.
/// The host lists every installed SDK, whatever `global.json` says.
fn listed(dotnet: &Path) -> Option<Vec<String>> {
    Some(sdks(&host_list(dotnet, "--list-sdks")?))
}

/// What `dotnet <flag>` prints, or `None` when it fails or runs past a few seconds. Remembered for the life of the
/// process.
fn host_list(dotnet: &Path, flag: &'static str) -> Option<String> {
    type Found = Mutex<HashMap<(PathBuf, &'static str), Option<String>>>;
    static FOUND: OnceLock<Found> = OnceLock::new();
    let key = (dotnet.to_owned(), flag);
    if let Some(found) = FOUND.get_or_init(Found::default).lock().expect("SDK lock").get(&key) {
        return found.clone();
    }
    let found = run_host(dotnet, flag);
    FOUND
        .get_or_init(Found::default)
        .lock()
        .expect("SDK lock")
        .insert(key, found.clone());
    found
}

/// What `dotnet <flag>` prints, asked in a fresh temporary directory; `None` for a batch-file `dotnet`, which doctor
/// never runs ([`super::lookup::asked`]).
fn run_host(dotnet: &Path, flag: &str) -> Option<String> {
    let environment: std::collections::BTreeMap<String, String> = ["PATH", "SystemRoot"]
        .into_iter()
        .filter_map(|name| Some((name.to_owned(), std::env::var(name).ok()?)))
        .collect();
    // Away from any checkout, in a fresh directory of its own, so no global.json is in the way.
    let away = tempfile::Builder::new().prefix(super::lookup::PROBE_PREFIX).tempdir().ok()?;
    super::lookup::asked(
        Command::new(dotnet)
            .arg(flag)
            .current_dir(away.path())
            .env_clear()
            .envs(environment)
            .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
            .env("DOTNET_NOLOGO", "1"),
    )
}

/// `dotnet --list-sdks` output, one `10.0.100 [/usr/share/dotnet/sdk]` per SDK: the versions.
fn sdks(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|version| Version::parse(version).is_some())
        .map(str::to_owned)
        .collect()
}

/// The SDK versions installed in `directory/sdk`, for `sdk.paths`.
fn installed_in(directory: &Path) -> Vec<String> {
    std::fs::read_dir(directory.join("sdk"))
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|version| Version::parse(version).is_some())
        .collect()
}

/// Why the SDK resolver would find none of the installed SDKs (`host`: `dotnet --list-sdks`) that `pin` accepts, or
/// `None` when one is there. `host` is `None` when it couldn't be listed. `shown` names the `global.json`.
fn unmet(pin: &Pin, shown: &str, dotnet: &str, host: impl Fn() -> Option<Vec<String>>) -> Option<String> {
    let directory = pin.file.parent().unwrap_or(Path::new(""));
    let mut installed = Vec::new();
    for path in pin.paths.clone().unwrap_or_else(|| vec!["$host$".to_owned()]) {
        if path == "$host$" {
            installed.extend(host()?);
        } else {
            installed.extend(installed_in(&directory.join(path)));
        }
    }
    if installed
        .iter()
        .filter_map(|version| Version::parse(version))
        .any(|version| pin.accepts(&version))
    {
        return None;
    }
    let has = if installed.is_empty() {
        "no SDK".to_owned()
    } else {
        format!("only {}", installed.join(", "))
    };
    Some(format!(
        "{shown} pins .NET SDK {} (rollForward {}: {}), but {dotnet} has {has}, so .NET extraction fails with \"A compatible .NET SDK was not found\": install an SDK it accepts, or change global.json",
        pin.written,
        pin.roll_forward,
        pin.accepted()
    ))
}

/// What the .NET built-in `definition` of the project at `project` needs installed and
/// doesn't have: the `dotnet` it runs (`inputs.dotnet`, else `dotnet` on `PATH`) and, when it builds or restores, an
/// SDK that each `global.json` those commands resolve accepts. `files` are the project's, relative to it, among which
/// a NuGet restore that names no projects finds those it restores. `None` when it has them, when it runs no `dotnet` (it
/// reads a snapshot or restored assets). An extractor
/// command that runs `dotnet` may need only its runtime, and doctor already looks for its program.
pub(crate) fn need(project: &Path, files: &[String], definition: &Value) -> Option<String> {
    let id = crate::extractors::builtin(definition)?;
    if !BUILTINS.contains(&id) || !crate::extractors::builtin_requires_trust(definition) {
        return None;
    }
    let dotnet = match executable(&definition["inputs"])? {
        Ok(dotnet) => dotnet,
        Err(message) => return Some(message),
    };
    // Builds run from the project's directory, and NuGet is asked from each project file's; a NuGet restore runs from
    // each project file's alone. The SDK resolver starts from each.
    let built = built(id, &definition["inputs"], &in_scope(files, definition))?;
    let restores = id == "nuget-dependencies";
    // A restore skips a project it names that the revision lacks, or that's outside its scope: no pin of its applies.
    // One it finds itself is among the project's files, in scope already.
    let named = definition["inputs"].get("projects").is_some();
    let built: Vec<String> = if restores && named {
        in_scope(&built, definition)
            .into_iter()
            .filter(|file| folded(&project.join(file)).is_file())
            .collect()
    } else {
        built
    };
    let from_project = (!restores).then(|| project.to_owned());
    let directories: Vec<PathBuf> = from_project
        .into_iter()
        .chain(
            built
                .into_iter()
                .filter_map(|file| folded(&project.join(file)).parent().map(Path::to_owned)),
        )
        .collect();
    let mut seen = std::collections::BTreeSet::new();
    directories
        .iter()
        .filter_map(|directory| Pin::find(directory))
        .filter(|pin| seen.insert(pin.file.clone()))
        .find_map(|pin| {
            let shown = pin.file.strip_prefix(project).unwrap_or(&pin.file).display().to_string();
            unmet(&pin, &shown, &dotnet.display().to_string(), || listed(&dotnet))
        })
}

/// The project's `files` (relative to it) in `definition`'s scope, as extracting reads them: its globs expanded
/// against those files, so a path that looks like one but names a directory they hold (`src/[AB]`) is that directory.
fn in_scope(files: &[String], definition: &Value) -> Vec<String> {
    let Some(scope) = crate::runtime::effective_scope(definition) else {
        return files.to_vec();
    };
    let resolved: Vec<(String, String)> = files
        .iter()
        .filter_map(|file| Some((file.clone(), crate::project::resolve(file).ok()?)))
        .collect();
    let paths: Vec<String> = resolved.iter().map(|(_, path)| path.clone()).collect();
    let expanded = crate::runtime::scope::expand(&scope, &paths);
    let held = |path: &str| expanded.iter().any(|entry| path == entry || path.starts_with(&format!("{entry}/")));
    resolved.into_iter().filter(|(_, path)| held(path)).map(|(file, _)| file).collect()
}

/// `path` with `.` and each `name/..` folded away, so the `global.json` above it is the one its directory resolves.
fn folded(path: &Path) -> PathBuf {
    let mut folded = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                folded.pop();
            }
            other => folded.push(other),
        }
    }
    folded
}

/// The project files the built-in `id` builds or restores with the SDK, given `inputs` and the project's `files`: for
/// NuGet, those `inputs.projects` names, else every project file among `files`, as the restore finds them; `None`
/// when it runs only the prebuilt helper on the runtime (an EF Core or DI composition read from `inputs.assembly`).
fn built(id: &str, inputs: &Value, files: &[String]) -> Option<Vec<String>> {
    let named = |name: &str| -> Vec<String> {
        match &inputs[name] {
            Value::String(file) => vec![file.clone()],
            Value::Array(files) => files.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
            _ => Vec::new(),
        }
    };
    match id {
        "nuget-dependencies" if inputs.get("projects").is_some() => Some(named("projects")),
        "nuget-dependencies" => Some(crate::extractors::nuget_project_files(files)),
        _ => inputs.get("project").is_some().then(|| named("project")),
    }
}

/// The `dotnet` that `inputs` names, or why it isn't there; `None` for one named by a relative path, which doctor
/// doesn't look for.
fn executable(inputs: &Value) -> Option<Result<PathBuf, String>> {
    let configured = inputs["dotnet"].as_str().unwrap_or("dotnet");
    let found = if configured.contains(['/', '\\']) {
        let path = Path::new(configured);
        if !path.is_absolute() {
            return None;
        }
        path.is_file()
            .then(|| path.to_owned())
            .ok_or_else(|| format!("inputs.dotnet names {configured}, which doesn't exist"))
    } else {
        // Found as the extractor starts it: on Windows, as an `.exe`, and never in a relative directory.
        super::lookup::built_in_program(configured, &std::env::var_os("PATH")?).ok_or_else(|| {
            format!("{configured} isn't on PATH: .NET extractors build with the project's own .NET SDK, which Projections never installs")
        })
    };
    // Named or found, only a file this process may start is asked.
    match &found {
        Ok(path) if !super::lookup::executable(path) => None,
        _ => Some(found),
    }
}

#[cfg(test)]
mod tests;
