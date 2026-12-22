//! `Package.resolved`: the version, revision or branch SwiftPM resolved each
//! package to, in the formats SwiftPM 5.5 and earlier (version 1), 5.6 to 5.9
//! (version 2) and 5.10 onward (version 3) write.

use crate::failure::failing;
use crate::manifest::{identity, supplied_identity};
use anyhow::{Context as _, Result, bail};
use projections_extractor_sdk::{Context, Diagnostic, array, fail, object, parse_json, text, without_bom};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pin {
    pub identity: String,
    /// `remoteSourceControl`, `localSourceControl` or `registry`.
    pub kind: String,
    /// The repository URL or path, or the registry ID.
    pub location: String,
    pub version: Option<String>,
    pub revision: Option<String>,
    pub branch: Option<String>,
}

/// The pins the revision's `Package.resolved` at `path` records, sorted by identity, failing as the Swift built-ins
/// report it: one that doesn't parse, or of a version it doesn't read, says what to do.
pub fn read_file(cx: &Context, path: &str) -> Result<Vec<Pin>> {
    let source = cx.read_source(path).map_err(|error| {
        failing(
            "Package.resolved can't be read: save it as UTF-8, at most 32 MiB, or resolve the packages again to rewrite it",
            Some(path),
            error,
        )
    })?;
    let document = parse_json(without_bom(&source))
        .context("Cannot read JSON input")
        .map_err(|error| failing(UNREADABLE, Some(path), error))?;
    if !matches!(document["version"].as_u64(), Some(1..=3)) && document.is_object() {
        return Err(fail(
            "This extractor doesn't read this version of Package.resolved: upgrade Projections, or report it if the newest release can't read it either",
            Some(Diagnostic::new(unsupported(&document)).at(path, None)),
        ));
    }
    read(&document).map_err(|error| failing(UNREADABLE, Some(path), error))
}

/// The failure of a `Package.resolved` that doesn't parse.
const UNREADABLE: &str = "Package.resolved doesn't parse: fix it, or resolve the packages again to rewrite it";

/// Why `document`'s version isn't read.
fn unsupported(document: &Value) -> String {
    format!("Unsupported Package.resolved version {}; expected 1, 2 or 3", document["version"])
}

/// The pins `document` records, sorted by identity.
pub fn read(document: &Value) -> Result<Vec<Pin>> {
    object(document, "Package.resolved")?;
    let mut pins = match document["version"].as_u64() {
        Some(1) => array(&document["object"]["pins"], "Package.resolved object.pins")?
            .iter()
            .map(|pin| {
                let location = text(&pin["repositoryURL"], "pin.repositoryURL")?;
                Ok(Pin {
                    identity: identity(location),
                    kind: "remoteSourceControl".into(),
                    location: location.into(),
                    ..state(&pin["state"])
                })
            })
            .collect::<Result<Vec<_>>>()?,
        Some(2 | 3) => array(&document["pins"], "Package.resolved pins")?
            .iter()
            .map(|pin| {
                let location = text(&pin["location"], "pin.location")?;
                Ok(Pin {
                    identity: supplied_identity(text(&pin["identity"], "pin.identity")?, location),
                    kind: text(&pin["kind"], "pin.kind")?.into(),
                    location: location.into(),
                    ..state(&pin["state"])
                })
            })
            .collect::<Result<Vec<_>>>()?,
        _ => bail!(unsupported(document)),
    };
    pins.sort_by(|a, b| a.identity.cmp(&b.identity));
    Ok(pins)
}

fn state(state: &Value) -> Pin {
    let field = |name: &str| state[name].as_str().filter(|value| !value.is_empty()).map(str::to_owned);
    Pin {
        identity: String::new(),
        kind: String::new(),
        location: String::new(),
        version: field("version"),
        revision: field("revision"),
        branch: field("branch"),
    }
}

#[cfg(test)]
mod tests {
    use super::read;
    use serde_json::json;

    #[test]
    fn an_identity_swiftpm_took_from_credentials_is_read_from_the_cleaned_location() {
        for version in [2, 3] {
            let document = json!({"version": version, "pins": [
                {"identity": "canary-swift@bare.example.test", "kind": "remoteSourceControl",
                    "location": "https://canary-swift@bare.example.test", "state": {"version": "1.0.0"}},
                {"identity": "kit", "kind": "remoteSourceControl",
                    "location": "https://github.example.test/o/Kit.git", "state": {"version": "2.0.0"}}
            ]});
            let identities: Vec<String> = read(&document).unwrap().into_iter().map(|pin| pin.identity).collect();
            assert_eq!(identities, ["bare.example.test", "kit"], "version {version}");
        }
    }

    #[test]
    fn pathless_locations_on_one_port_keep_their_hosts_apart() {
        let pin = |host: &str| {
            json!({"identity": format!("canary-swift@{host}:8443"), "kind": "remoteSourceControl",
                "location": format!("https://canary-swift@{host}:8443"), "state": {"version": "1.0.0"}})
        };
        let document = json!({"version": 3, "pins": [pin("one.example.test"), pin("two.example.test")]});
        let identities: Vec<String> = read(&document).unwrap().into_iter().map(|pin| pin.identity).collect();
        assert_eq!(identities, ["one.example.test:8443", "two.example.test:8443"]);
    }
}
