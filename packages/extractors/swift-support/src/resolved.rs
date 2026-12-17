//! `Package.resolved`: the version, revision or branch SwiftPM resolved each
//! package to, in the formats SwiftPM 5.5 and earlier (version 1), 5.6 to 5.9
//! (version 2) and 5.10 onward (version 3) write.

use crate::manifest::{identity, supplied_identity};
use anyhow::{Result, bail};
use projections_extractor_sdk::{array, object, text};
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
        _ => bail!("Unsupported Package.resolved version {}; expected 1, 2 or 3", document["version"]),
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

    #[test]
    fn a_url_s_query_and_fragment_are_no_part_of_its_identity() {
        for location in [
            "https://canary-swift@host.example.test#main",
            "https://canary-swift@host.example.test/?ref=main",
            "https://canary-swift@host.example.test",
        ] {
            assert_eq!(crate::identity(location), "host.example.test", "{location}");
        }
        assert_eq!(crate::identity("https://git.example.test/o/Kit.git?ref=main#x"), "kit");
    }
}
