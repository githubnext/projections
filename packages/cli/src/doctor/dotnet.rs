//! The .NET SDK a project's `global.json` pins, and whether the `dotnet` a .NET
//! extractor runs has an SDK it accepts: without one, every .NET extraction
//! fails with "A compatible .NET SDK was not found".

use serde_json::Value;
use std::{
    cmp::Ordering,
    collections::HashMap,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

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
/// The host lists every installed SDK, whatever `global.json` says. Remembered for the life of the process.
fn listed(dotnet: &Path) -> Option<Vec<String>> {
    type Found = Mutex<HashMap<PathBuf, Option<Vec<String>>>>;
    static FOUND: OnceLock<Found> = OnceLock::new();
    if let Some(found) = FOUND.get_or_init(Found::default).lock().expect("SDK lock").get(dotnet) {
        return found.clone();
    }
    let found = list_sdks(dotnet);
    FOUND
        .get_or_init(Found::default)
        .lock()
        .expect("SDK lock")
        .insert(dotnet.to_owned(), found.clone());
    found
}

fn list_sdks(dotnet: &Path) -> Option<Vec<String>> {
    let mut child = Command::new(dotnet)
        .arg("--list-sdks")
        // Away from any checkout, so no global.json is in the way.
        .current_dir(std::env::temp_dir())
        .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
        .env("DOTNET_NOLOGO", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < Duration::from_secs(10) => std::thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    let mut output = String::new();
    child.stdout.take()?.read_to_string(&mut output).ok()?;
    status.success().then(|| sdks(&output))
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

/// What the .NET extractor `definition` of the project at `project` needs installed and doesn't have: the `dotnet`
/// it runs (`inputs.dotnet`, else `dotnet` on `PATH`), with an SDK the nearest `global.json` above the project it
/// builds accepts. `None` when it has them, when it runs no `dotnet` (it reads a snapshot), or when telling would
/// mean running the repository's own `dotnet`.
pub(crate) fn need(project: &Path, definition: &Value) -> Option<String> {
    let runs_dotnet = match &definition["extractor"] {
        Value::String(builtin) => BUILTINS.contains(&builtin.as_str()) && crate::extractors::requires_trust(definition),
        extractor => extractor["command"][0]
            .as_str()
            .is_some_and(|program| ["dotnet", "dotnet.exe"].contains(&program)),
    };
    if !runs_dotnet {
        return None;
    }
    let configured = definition["inputs"]["dotnet"].as_str().unwrap_or("dotnet");
    let dotnet = if configured.contains(['/', '\\']) {
        let path = Path::new(configured);
        if !path.is_absolute() {
            return None;
        }
        if !path.is_file() {
            return Some(format!("inputs.dotnet names {configured}, which doesn't exist"));
        }
        path.to_owned()
    } else {
        match crate::runtime::which_in(configured, &std::env::var_os("PATH")?) {
            Some(path) => path,
            None => {
                return Some(format!(
                    "{configured} isn't on PATH: .NET extractors build with the project's own .NET SDK, which Projections never installs"
                ));
            }
        }
    };
    // The project file it builds, else the first it restores, else the project's directory.
    let built = definition["inputs"]["project"]
        .as_str()
        .or_else(|| definition["inputs"]["projects"][0].as_str())
        .and_then(|file| project.join(file).parent().map(Path::to_owned))
        .unwrap_or_else(|| project.to_owned());
    let pin = Pin::find(&built)?;
    let shown = pin.file.strip_prefix(project).unwrap_or(&pin.file).display().to_string();
    unmet(&pin, &shown, &dotnet.display().to_string(), || listed(&dotnet))
}

#[cfg(test)]
mod tests {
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
        std::fs::write(
            root.path().join("global.json"),
            r#"{"sdk": {"version": "1.0.100", "rollForward": "disable"}}"#,
        )
        .unwrap();
        let snapshot = json!({"extractor": "efcore-schema", "inputs": {"snapshot": "schema.json"}});
        assert_eq!(super::need(root.path(), &snapshot), None);
        assert_eq!(super::need(root.path(), &json!({"extractor": "rails-schema"})), None);
        // The repository's own dotnet isn't run to ask.
        let own = json!({"extractor": "dotnet-public-api", "inputs": {"project": "App.csproj", "dotnet": "./.dotnet/dotnet"}});
        assert_eq!(super::need(root.path(), &own), None);
        let absent = json!({"extractor": "dotnet-public-api", "inputs": {"project": "App.csproj", "dotnet": "/nonexistent/dotnet"}});
        assert!(super::need(root.path(), &absent).unwrap().contains("doesn't exist"));
    }
}
