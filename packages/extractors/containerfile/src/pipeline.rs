//! The stages themselves ([`Stage`], [`Pipeline`]), a factory for each, and [`defaults`], the `container-images`
//! built-in. Each recognizer stage runs a pure function of the read files ([`crate::recognizers`]) and adds the facts it
//! returns; [`recognizer`] makes a stage of a team's own.

use crate::image::{Fact, Image};
use crate::model::Containerfile;
use crate::{Options, recognizers};
use projections_extractor_sdk::pipeline;
use serde_json::{Value, json};

/// Adds each stage's base image, or the earlier stage it builds on.
pub const STAGE_BASE_IMAGES: &str = "container-images/base-images";
/// Relates each stage to the earlier stages it copies from.
pub const STAGE_COPIES: &str = "container-images/copies";
/// Marks whether each base image comes from an approved registry, when the definition names some.
pub const STAGE_REGISTRIES: &str = "container-images/registries";
/// Adds what each digest-pinned base image's manifest says, its layers and their size, to the stage's `builds-on`, when
/// the definition looks manifests up.
pub const STAGE_MANIFESTS: &str = "container-images/manifests";
/// Adds the files `RUN` downloads with `curl` or `wget`, and whether a checksum check follows.
pub const STAGE_CURL_DOWNLOADS: &str = "container-images/curl-downloads";
/// Adds the URLs `ADD` downloads, checked when they have `--checksum`.
pub const STAGE_ADD_DOWNLOADS: &str = "container-images/add-downloads";
/// Adds the packages `apt-get install` installs.
pub const STAGE_APT_PACKAGES: &str = "container-images/apt-packages";
/// Adds the packages `apk add` installs.
pub const STAGE_APK_PACKAGES: &str = "container-images/apk-packages";

/// One named step of a composition.
pub type Stage = pipeline::Stage<pipeline::Plain<Image>>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<pipeline::Plain<Image>>;

/// A stage named `name` that runs `recognize` over each file read and adds the facts it returns: how a team adds a
/// recognizer for its own idiom, such as an install script that takes a tool's name, version and checksum.
pub fn recognizer(name: &str, recognize: impl Fn(&Containerfile) -> Vec<Fact> + 'static) -> Stage {
    Stage::new(name, move |image| {
        let facts: Vec<Fact> = image.files.iter().flat_map(&recognize).collect();
        image.add(facts);
        Ok(())
    })
}

/// The base images stage ([`STAGE_BASE_IMAGES`]): each stage's image, or the earlier stage it builds on.
pub fn base_images() -> Stage {
    recognizer(STAGE_BASE_IMAGES, recognizers::base_images)
}

/// The copies stage ([`STAGE_COPIES`]): each `COPY --from` an earlier stage.
pub fn copies() -> Stage {
    recognizer(STAGE_COPIES, recognizers::copies)
}

/// The registries stage ([`STAGE_REGISTRIES`]): with `approved` registries, each base image's
/// `data.approvedRegistry` says whether its registry (`docker.io` when it names none) is one of them; one whose registry a
/// variable without a default decides never is. With none, it marks nothing.
pub fn registries(approved: Vec<String>) -> Stage {
    Stage::new(STAGE_REGISTRIES, move |image| {
        if approved.is_empty() {
            return Ok(());
        }
        for entity in image.of_kind("image") {
            // One whose registry a variable decides has none: it is never approved.
            let registry = entity["data"]["registry"].as_str();
            let ok = registry.is_some_and(|registry| approved.iter().any(|approved| approved == registry));
            entity["data"]["approvedRegistry"] = json!(ok);
        }
        Ok(())
    })
}

/// The curl downloads stage ([`STAGE_CURL_DOWNLOADS`]): files `RUN` downloads with `curl` or `wget`, and their checks.
pub fn curl_downloads() -> Stage {
    recognizer(STAGE_CURL_DOWNLOADS, recognizers::curl_downloads)
}

/// The ADD downloads stage ([`STAGE_ADD_DOWNLOADS`]): URLs `ADD` downloads, and their `--checksum`.
pub fn add_downloads() -> Stage {
    recognizer(STAGE_ADD_DOWNLOADS, recognizers::add_checksums)
}

/// The apt packages stage ([`STAGE_APT_PACKAGES`]).
pub fn apt_packages() -> Stage {
    recognizer(STAGE_APT_PACKAGES, recognizers::apt_packages)
}

/// The apk packages stage ([`STAGE_APK_PACKAGES`]).
pub fn apk_packages() -> Stage {
    recognizer(STAGE_APK_PACKAGES, recognizers::apk_packages)
}

/// The `container-images` built-in: its stages, in order, each made by its factory with its part of `options`.
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        base_images(),
        copies(),
        registries(options.approved_registries.clone()),
        manifests(),
        curl_downloads(),
        add_downloads(),
        apt_packages(),
        apk_packages(),
    ])
}

/// The manifests stage ([`STAGE_MANIFESTS`]): each `builds-on` from a stage to a base image it pins by digest gets what
/// that image's manifest says ([`crate::manifests::Summary`]): `mediaType`, `layers` (their count) and `size` (their
/// compressed bytes in all), and for an index its `platforms`, with the layers of the one the stage's `--platform`
/// names. One whose manifest wasn't found or couldn't be used gets nothing, and a note says why. Without manifests
/// looked up it changes nothing.
pub fn manifests() -> Stage {
    Stage::new(STAGE_MANIFESTS, |image| {
        let Some(manifests) = &image.manifests else {
            return Ok(());
        };
        let platform = |stage: &Value| -> Option<String> {
            let entity = image.entities.iter().find(|entity| entity["id"] == *stage)?;
            entity["data"]["platform"].as_str().map(str::to_owned)
        };
        let mut found = vec![];
        for (index, edge) in image.relationships.iter().enumerate() {
            let Some(digest) = edge["data"]["digest"].as_str() else { continue };
            if edge["kind"] != "builds-on" {
                continue;
            }
            if let Some(summary) = manifests.summary(digest, platform(&edge["from"]).as_deref()) {
                found.push((index, summary.clone()));
            }
        }
        for (index, summary) in found {
            let data = &mut image.relationships[index]["data"];
            data["mediaType"] = json!(summary.media_type);
            if let Some(layers) = summary.layers {
                data["layers"] = json!(layers);
            }
            if let Some(size) = summary.size {
                data["size"] = json!(size);
            }
            if let Some(platforms) = summary.platforms {
                data["platforms"] = json!(platforms);
            }
        }
        Ok(())
    })
}
