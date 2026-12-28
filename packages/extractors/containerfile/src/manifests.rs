//! Image manifests: what a registry says a digest-pinned base image is made of, its layers and their compressed sizes,
//! read from manifests saved beside the Containerfiles (`inputs.manifestsPath`).
//! The bytes are data: a manifest is used only when the sha256 of its exact bytes is the digest the `FROM`
//! pins, it is bounded ([`MAX_MANIFEST_BYTES`], [`MAX_LAYERS`], [`MAX_PLATFORMS`]) and parsed into plain records, and
//! nothing it holds but its media type, its layers' count and sizes, and its platforms reaches the extraction: no URL,
//! annotation or other text of the registry's, and a manifest that can't be used is named by its digest and the `FROM`
//! that pins it, never quoted.

use crate::model::{Containerfile, ImageReference};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// The most a manifest or an index may hold, in bytes: what registries accept.
pub const MAX_MANIFEST_BYTES: usize = 4 * 1024 * 1024;
/// The most layers a manifest may list.
pub const MAX_LAYERS: usize = 1024;
/// The most manifests an index may list.
pub const MAX_PLATFORMS: usize = 256;

/// The media types read: OCI's and Docker's image manifests and indexes (manifest lists).
const IMAGE_TYPES: [&str; 2] = [
    "application/vnd.oci.image.manifest.v1+json",
    "application/vnd.docker.distribution.manifest.v2+json",
];
const INDEX_TYPES: [&str; 2] = [
    "application/vnd.oci.image.index.v1+json",
    "application/vnd.docker.distribution.manifest.list.v2+json",
];

/// A digest-pinned base image to look up: its registry, repository and digest, the platform its stage asks for, and
/// the `FROM` that pins it, which a note about it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lookup {
    pub registry: String,
    pub repository: String,
    /// `sha256:` and 64 lower-case hexadecimal digits.
    pub digest: String,
    /// The stage's `--platform` (`linux/arm64`), when it names one without a variable.
    pub platform: Option<String>,
    pub file: String,
    pub line: usize,
}

impl Lookup {
    /// Where a note about it points: `the FROM on line 3 in Dockerfile`.
    fn at(&self) -> String {
        format!("the FROM on line {} in {}", self.line, self.file)
    }
}

/// Each base image the files pin by a sha256 digest, once per digest and platform, in file and line order. One pinned
/// by tag or not at all, or whose registry or repository a variable decides, has nothing to look up.
pub fn lookups(files: &[Containerfile]) -> Vec<Lookup> {
    let mut lookups: Vec<Lookup> = vec![];
    for file in files {
        for stage in &file.stages {
            let image: &ImageReference = &stage.from.image;
            let Some(digest) = image.digest.as_deref().filter(|digest| is_sha256(digest)) else {
                continue;
            };
            if image.registry_unresolved() || image.name.contains('$') {
                continue;
            }
            let (registry, repository) = image.canonical();
            let platform = stage.from.platform.clone().filter(|platform| !platform.contains('$'));
            let known = lookups.iter().any(|known| known.digest == digest && known.platform == platform);
            if !known {
                lookups.push(Lookup {
                    registry,
                    repository,
                    digest: digest.to_owned(),
                    platform,
                    file: file.path.clone(),
                    line: stage.from.line,
                });
            }
        }
    }
    lookups
}

/// Whether `digest` is `sha256:` and 64 lower-case hexadecimal digits.
pub fn is_sha256(digest: &str) -> bool {
    digest
        .strip_prefix("sha256:")
        .is_some_and(|hex| hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

/// What a manifest says of an image: its media type, and its layers' count and compressed size in all; for an index,
/// its platforms, and the layers of the one its stage asks for, if it asks for one and the index has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub media_type: String,
    pub layers: Option<usize>,
    pub size: Option<u64>,
    pub platforms: Option<Vec<String>>,
}

/// Why a manifest can't be used, as a note says it after naming the manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unusable {
    /// None was found for its digest: the saved manifests don't hold it.
    Missing(String),
    /// Its bytes are more than [`MAX_MANIFEST_BYTES`].
    TooLarge,
    /// The sha256 of its bytes isn't its digest.
    Mismatch,
    /// It isn't a manifest or an index this reads, or lists too much.
    Invalid(String),
}

impl std::fmt::Display for Unusable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Unusable::Missing(why) => write!(f, "{why}"),
            Unusable::TooLarge => write!(f, "which is larger than {MAX_MANIFEST_BYTES} bytes"),
            Unusable::Mismatch => write!(f, "whose sha256 isn't its digest"),
            Unusable::Invalid(why) => write!(f, "which {why}"),
        }
    }
}

/// The manifests looked up, summarized by digest and platform, and a note for each that couldn't be used.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifests {
    summaries: BTreeMap<(String, Option<String>), Summary>,
    /// Each as a skipped note says it: `the manifest sha256:… of the FROM on line 3 in Dockerfile, whose sha256 isn't
    /// its digest`.
    pub notes: Vec<String>,
}

impl Manifests {
    /// What the manifest of `digest` says for a stage asking for `platform`, if it could be used.
    pub fn summary(&self, digest: &str, platform: Option<&str>) -> Option<&Summary> {
        let platform = platform.filter(|platform| !platform.contains('$')).map(str::to_owned);
        self.summaries.get(&(digest.to_owned(), platform))
    }
}

/// The manifests of `lookups`, each read with `fetch` (its bytes for a lookup and a digest, which for an index's picked
/// platform is the child's), verified and summarized. A child manifest is fetched only for a stage that names a
/// platform the index has. It fails only when `fetch` does, for a failure no lookup would escape.
pub fn gather(
    lookups: &[Lookup],
    mut fetch: impl FnMut(&Lookup, &str) -> anyhow::Result<Result<Vec<u8>, Unusable>>,
) -> anyhow::Result<Manifests> {
    let mut manifests = Manifests::default();
    // Each digest is fetched and read once, however many stages pin it; what is kept is what was read, never the bytes.
    let mut read: BTreeMap<String, Result<Parsed, Unusable>> = BTreeMap::new();
    let mut get = |lookup: &Lookup, digest: &str| -> anyhow::Result<Result<Parsed, Unusable>> {
        if let Some(known) = read.get(digest) {
            return Ok(known.clone());
        }
        let parsed = fetch(lookup, digest)?.and_then(|bytes| verified(digest, &bytes));
        read.insert(digest.to_owned(), parsed.clone());
        Ok(parsed)
    };
    for lookup in lookups {
        let mut note = |digest: &str, why: &Unusable| {
            manifests
                .notes
                .push(format!("the manifest {} of {}, {why}", short(digest), lookup.at()));
        };
        let summary = match get(lookup, &lookup.digest)? {
            Err(why) => {
                note(&lookup.digest, &why);
                continue;
            }
            Ok(Parsed::Image { media_type, layers }) => image_summary(media_type, &layers),
            Ok(Parsed::Index { media_type, entries }) => {
                let mut summary = Summary {
                    media_type,
                    layers: None,
                    size: None,
                    platforms: Some(platforms(&entries)),
                };
                if let Some(wanted) = lookup.platform.as_deref() {
                    match pick(&entries, wanted) {
                        None => note(&lookup.digest, &Unusable::Invalid(format!("has no manifest for {wanted}"))),
                        Some(child) => match get(lookup, &child)? {
                            Ok(Parsed::Image { layers, .. }) => {
                                let image = image_summary(String::new(), &layers);
                                summary.layers = image.layers;
                                summary.size = image.size;
                            }
                            Ok(Parsed::Index { .. }) => note(&child, &Unusable::Invalid("is an index inside an index".into())),
                            Err(why) => note(&child, &why),
                        },
                    }
                }
                summary
            }
        };
        manifests
            .summaries
            .insert((lookup.digest.clone(), lookup.platform.clone()), summary);
    }
    Ok(manifests)
}

/// `digest` shortened for a note: `sha256:` and its first 12 digits.
fn short(digest: &str) -> String {
    digest.chars().take("sha256:".len() + 12).collect::<String>() + "…"
}

/// What a manifest is, read.
#[derive(Clone)]
enum Parsed {
    Image { media_type: String, layers: Vec<Descriptor> },
    Index { media_type: String, entries: Vec<Entry> },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Raw {
    schema_version: Option<u32>,
    media_type: Option<String>,
    layers: Option<Vec<Descriptor>>,
    manifests: Option<Vec<Entry>>,
}

#[derive(Clone, Deserialize)]
struct Descriptor {
    size: u64,
}

#[derive(Clone, Deserialize)]
struct Entry {
    digest: String,
    platform: Option<Platform>,
}

#[derive(Clone, Deserialize)]
struct Platform {
    os: String,
    architecture: String,
    variant: Option<String>,
}

impl Platform {
    fn name(&self) -> String {
        match &self.variant {
            Some(variant) => format!("{}/{}/{variant}", self.os, self.architecture),
            None => format!("{}/{}", self.os, self.architecture),
        }
    }
}

/// `bytes`, the manifest of `digest`, verified and read: bounded, its sha256 `digest`, and a manifest or index of a
/// media type this reads.
fn verified(digest: &str, bytes: &[u8]) -> Result<Parsed, Unusable> {
    if bytes.len() > MAX_MANIFEST_BYTES {
        return Err(Unusable::TooLarge);
    }
    let hex = digest.strip_prefix("sha256:").unwrap_or_default();
    let actual: String = Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect();
    if actual != hex {
        return Err(Unusable::Mismatch);
    }
    let invalid = |why: &str| Unusable::Invalid(why.to_owned());
    let raw: Raw = serde_json::from_slice(bytes).map_err(|_| invalid("isn't a manifest's JSON"))?;
    if raw.schema_version != Some(2) {
        return Err(invalid("isn't schema version 2"));
    }
    let media_type = raw.media_type.unwrap_or_default();
    match (raw.layers, raw.manifests) {
        (Some(layers), None) if media_type.is_empty() || IMAGE_TYPES.contains(&media_type.as_str()) => {
            if layers.len() > MAX_LAYERS {
                return Err(Unusable::Invalid(format!("lists more than {MAX_LAYERS} layers")));
            }
            let media_type = if media_type.is_empty() {
                IMAGE_TYPES[0].to_owned()
            } else {
                media_type
            };
            Ok(Parsed::Image { media_type, layers })
        }
        (None, Some(entries)) if media_type.is_empty() || INDEX_TYPES.contains(&media_type.as_str()) => {
            if entries.len() > MAX_PLATFORMS {
                return Err(Unusable::Invalid(format!("lists more than {MAX_PLATFORMS} manifests")));
            }
            if entries.iter().any(|entry| !is_sha256(&entry.digest)) {
                return Err(invalid("lists a manifest without a sha256 digest"));
            }
            let media_type = if media_type.is_empty() {
                INDEX_TYPES[0].to_owned()
            } else {
                media_type
            };
            Ok(Parsed::Index { media_type, entries })
        }
        _ => Err(invalid("isn't an image manifest or index this reads")),
    }
}

/// An image manifest's summary: its layers' count and their sizes added up.
fn image_summary(media_type: String, layers: &[Descriptor]) -> Summary {
    // At most MAX_LAYERS sizes of at most u64::MAX each: saturating, a sum past it is no smaller than any real one.
    let size = layers.iter().fold(0u64, |sum, layer| sum.saturating_add(layer.size));
    Summary {
        media_type,
        layers: Some(layers.len()),
        size: Some(size),
        platforms: None,
    }
}

/// The platforms an index lists, each once, in its order: not the `unknown/unknown` of a build's attestations, nor one
/// whose name isn't a platform's.
fn platforms(entries: &[Entry]) -> Vec<String> {
    let mut platforms: Vec<String> = vec![];
    for entry in entries {
        let Some(platform) = &entry.platform else { continue };
        let name = platform.name();
        let plain = name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'_' | b'-'));
        if plain && name.len() <= 64 && platform.os != "unknown" && !platforms.contains(&name) {
            platforms.push(name);
        }
    }
    platforms
}

/// The digest of the index's manifest for `wanted` (`linux/arm64`, `linux/arm/v7`): the first whose OS and
/// architecture are its, and its variant when it names one.
fn pick(entries: &[Entry], wanted: &str) -> Option<String> {
    let mut parts = wanted.split('/');
    let (os, architecture, variant) = (parts.next()?, parts.next()?, parts.next());
    entries
        .iter()
        .find(|entry| {
            entry.platform.as_ref().is_some_and(|platform| {
                platform.os == os
                    && platform.architecture == architecture
                    && variant.is_none_or(|variant| platform.variant.as_deref() == Some(variant))
            })
        })
        .map(|entry| entry.digest.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn digest(bytes: &[u8]) -> String {
        let hex: String = Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect();
        format!("sha256:{hex}")
    }

    #[test]
    fn a_digest_is_sha256_and_64_lower_case_digits() {
        assert!(is_sha256(&format!("sha256:{}", "a".repeat(64))));
        assert!(!is_sha256(&format!("sha256:{}", "A".repeat(64))));
        assert!(!is_sha256(&format!("sha512:{}", "a".repeat(64))));
        assert!(!is_sha256("sha256:abc"));
        assert!(!is_sha256(&format!("sha256:{}/../x", "a".repeat(60))));
    }

    #[test]
    fn a_manifest_is_used_only_when_its_bytes_are_its_digest() {
        let bytes = br#"{"schemaVersion":2,"layers":[{"size":10},{"size":32}]}"#;
        let Ok(Parsed::Image { media_type, layers }) = verified(&digest(bytes), bytes) else {
            panic!("not read");
        };
        assert_eq!(media_type, IMAGE_TYPES[0]);
        assert_eq!(image_summary(media_type, &layers).size, Some(42));
        assert!(matches!(verified(&digest(b"other"), bytes), Err(Unusable::Mismatch)));
        let schema1 = br#"{"schemaVersion":1,"layers":[]}"#;
        assert!(matches!(verified(&digest(schema1), schema1), Err(Unusable::Invalid(_))));
        let negative = br#"{"schemaVersion":2,"layers":[{"size":-1}]}"#;
        assert!(matches!(verified(&digest(negative), negative), Err(Unusable::Invalid(_))));
    }

    #[test]
    fn an_index_picks_the_platform_its_stage_asks_for() {
        let entry = |os: &str, architecture: &str, variant: Option<&str>| Entry {
            digest: format!("sha256:{}", architecture.len().to_string().repeat(64)),
            platform: Some(Platform {
                os: os.into(),
                architecture: architecture.into(),
                variant: variant.map(str::to_owned),
            }),
        };
        let entries = [
            entry("linux", "amd64", None),
            entry("linux", "arm", Some("v7")),
            entry("linux", "arm64", Some("v8")),
            entry("unknown", "unknown", None),
        ];
        assert_eq!(platforms(&entries), ["linux/amd64", "linux/arm/v7", "linux/arm64/v8"]);
        assert_eq!(pick(&entries, "linux/arm64"), Some(entries[2].digest.clone()));
        assert_eq!(pick(&entries, "linux/arm/v6"), None);
        assert_eq!(pick(&entries, "windows/amd64"), None);
        assert_eq!(pick(&entries, "linux"), None);
    }
}
