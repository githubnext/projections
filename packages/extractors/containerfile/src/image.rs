//! What stages share ([`Image`]): the Containerfiles read, and the entities and relationships the facts stages find
//! become ([`Fact`]).

use crate::manifests::Manifests;
use crate::model::{BuildStage, Containerfile, ImageReference};
use crate::{LIMITATIONS, LOOKED_UP};
use projections_extractor_sdk::{extraction, relationship};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// How many skipped notes the limitations list; the rest are counted.
const LISTED: usize = 5;

/// Where a fact was found: a file's build stage, by its [`BuildStage::key`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct At {
    pub file: String,
    pub stage: String,
    /// The fact's 1-based line.
    pub line: usize,
}

impl At {
    /// The fact at `line` of `stage` in `file`.
    pub fn new(file: &Containerfile, stage: &BuildStage, line: usize) -> Self {
        At {
            file: file.path.clone(),
            stage: stage.key(),
            line,
        }
    }

    /// The ID of the stage it is in.
    pub fn stage_id(&self) -> String {
        stage_id(&self.file, &self.stage)
    }
}

/// The ID of the build stage `stage` (its key) of `file`.
pub fn stage_id(file: &str, stage: &str) -> String {
    format!("stage:{file}#{stage}")
}

/// What a stage found in a Containerfile, which [`Image::add`] makes entities and relationships of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fact {
    /// A stage starts from an image (`FROM node:22@sha256:…`).
    BaseImage { at: At, written: String, image: ImageReference },
    /// A stage starts from an earlier stage of the same file (`FROM build`).
    BuildsOnStage { at: At, stage: String },
    /// A stage copies from an earlier stage of the same file (`COPY --from=build`).
    CopiesFrom { at: At, stage: String },
    /// A stage downloads a file.
    Download(Download),
    /// A stage installs a package with a package manager.
    Package(Package),
}

/// A file a stage downloads, and how it is checked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Download {
    pub at: At,
    /// What it is: the file's name without its version and extension, or a name the recognizer knows.
    pub name: String,
    pub url: String,
    pub version: Option<String>,
    /// Whether a checksum is checked after downloading it.
    pub checked: bool,
    /// The expected checksum, as written (`sha256:…`, or a variable left unexpanded), when the file states it.
    pub checksum: Option<String>,
    /// How it is downloaded and checked (`curl`, `ADD --checksum`), as the recognizer that found it names it.
    pub via: String,
}

/// A package a stage installs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Package {
    pub at: At,
    /// The package manager (`apt`, `apk`).
    pub manager: String,
    pub name: String,
    /// The version it is pinned to, if any.
    pub version: Option<String>,
}

impl Default for At {
    fn default() -> Self {
        At {
            file: String::new(),
            stage: "0".into(),
            line: 1,
        }
    }
}

/// What stages share: the Containerfiles, read, and the extraction's entities and relationships so far.
pub struct Image {
    /// The Containerfiles read, in path order.
    pub files: Vec<Containerfile>,
    /// The entities so far: one per build stage, and those [`Image::add`] makes of facts.
    pub entities: Vec<Value>,
    pub relationships: Vec<Value>,
    /// More metadata of the extraction, beside its source, counts and limitations.
    pub metadata: Map<String, Value>,
    /// What was skipped reading the files or by stages, as notes ("the RUN on line 4, …").
    pub skipped: Vec<String>,
    /// The manifests of digest-pinned base images, when the definition looks them up (`inputs.manifestsPath`),
    /// which the manifests stage ([`crate::manifests()`]) adds to each `builds-on`.
    pub manifests: Option<Manifests>,
}

impl Image {
    /// The state over `files`: an entity for each build stage, before any stage runs.
    pub fn new(files: Vec<Containerfile>) -> Self {
        let mut entities = vec![];
        let mut skipped = vec![];
        for file in &files {
            skipped.extend(file.skipped.iter().map(|note| format!("{note} in {}", file.path)));
            for stage in &file.stages {
                let mut data = json!({"file": file.path, "index": stage.index, "final": stage.index + 1 == file.stages.len()});
                if let Some(name) = &stage.name {
                    data["name"] = json!(name);
                }
                if let Some(platform) = &stage.from.platform {
                    data["platform"] = json!(platform);
                }
                let label = stage.name.clone().unwrap_or_else(|| format!("stage {}", stage.index));
                entities.push(entity(
                    &stage_id(&file.path, &stage.key()),
                    "stage",
                    &label,
                    data,
                    &file.path,
                    stage.from.line,
                ));
            }
        }
        Image {
            files,
            entities,
            relationships: vec![],
            metadata: Map::new(),
            skipped,
            manifests: None,
        }
    }

    /// Adds `facts` as entities and relationships from their stage. One whose entity's ID is already there adds only
    /// its relationship, so two recognizers finding one download show it once; when what it says differs, a skipped
    /// note names it.
    pub fn add(&mut self, facts: impl IntoIterator<Item = Fact>) {
        for fact in facts {
            let (entity, kind, from) = match fact {
                Fact::BaseImage { at, written, image } => {
                    let entity = image_entity(&at, &image);
                    let id = entity["id"].as_str().unwrap_or_default().to_owned();
                    if !self.entities.iter().any(|known| known["id"] == id.as_str()) {
                        self.entities.push(entity);
                    }
                    let mut edge = relationship("builds-on", &at.stage_id(), &id);
                    edge["data"] = reference(&written, &image);
                    self.relationships.push(edge);
                    continue;
                }
                Fact::BuildsOnStage { at, stage } => {
                    let edge = relationship("builds-on", &at.stage_id(), &stage_id(&at.file, &stage));
                    self.relationships.push(edge);
                    continue;
                }
                Fact::CopiesFrom { at, stage } => {
                    let edge = relationship("copies-from", &at.stage_id(), &stage_id(&at.file, &stage));
                    self.relationships.push(edge);
                    continue;
                }
                Fact::Download(download) => (Some(download_entity(&download)), "downloads", download.at.stage_id()),
                Fact::Package(package) => (Some(package_entity(&package)), "installs", package.at.stage_id()),
            };
            let Some(entity) = entity else { continue };
            let id = entity["id"].as_str().unwrap_or_default().to_owned();
            match self.entities.iter().find(|known| known["id"] == id.as_str()) {
                None => self.entities.push(entity),
                // The same one found twice is shown once; another with its ID is a limitation, not dropped unsaid.
                Some(known) if known["data"] != entity["data"] => self.skipped.push(collision(&entity)),
                Some(_) => {}
            }
            self.relationships.push(relationship(kind, &from, &id));
        }
    }

    /// The entities of `kind`.
    pub fn of_kind<'a>(&'a mut self, kind: &'a str) -> impl Iterator<Item = &'a mut Value> + 'a {
        self.entities.iter_mut().filter(move |entity| entity["kind"] == kind)
    }

    /// The extraction: entities and relationships by ID, and the skipped notes in its limitations.
    pub(crate) fn into_extraction(self) -> Value {
        let mut limitations: Vec<String> = LIMITATIONS.map(str::to_owned).into();
        if self.manifests.is_some() {
            // Layers and sizes are looked up: the first limitation no longer says they aren't shown, and another says for
            // which images they are.
            limitations[0] = LOOKED_UP[0].to_owned();
            limitations.insert(1, LOOKED_UP[1].to_owned());
        }
        limitations.extend(self.skipped.iter().take(LISTED).map(|note| format!("Skipped {note}.")));
        if self.skipped.len() > LISTED {
            limitations.push(format!("Skipped {} more.", self.skipped.len() - LISTED));
        }
        let mut metadata = self.metadata;
        metadata.insert("source".into(), json!("Containerfiles"));
        metadata.insert("files".into(), json!(self.files.len()));
        metadata.insert("limitations".into(), json!(limitations));
        let id = |item: &Value| item["id"].as_str().unwrap_or_default().to_owned();
        let mut entities = self.entities;
        entities.sort_by_key(id);
        let mut seen = BTreeSet::new();
        let mut relationships: Vec<Value> = self.relationships.into_iter().filter(|edge| seen.insert(id(edge))).collect();
        relationships.sort_by_key(id);
        extraction("architecture/v0", entities, relationships, Some(Value::Object(metadata)))
    }
}

/// The skipped note of `entity`, which another with its ID and other data was found before: a second download of a
/// file named alike in one stage, or a package installed twice at two versions.
fn collision(entity: &Value) -> String {
    let evidence = &entity["evidence"][0];
    format!(
        "the {} on line {}, which another with its ID ({}) was found before, in {}",
        entity["kind"].as_str().unwrap_or_default(),
        evidence["location"]["line"],
        entity["id"].as_str().unwrap_or_default(),
        evidence["source"].as_str().unwrap_or_default(),
    )
}

/// An entity read from line `line` of `file`.
fn entity(id: &str, kind: &str, label: &str, data: Value, file: &str, line: usize) -> Value {
    json!({
        "id": id,
        "kind": kind,
        "label": label,
        "data": data,
        "confidence": "authoritative",
        "evidence": [{"kind": "file", "source": file, "location": {"line": line}}],
    })
}

/// How an image is pinned: by digest, by a tag other than `latest`, or not at all.
pub fn pin(image: &ImageReference) -> &'static str {
    match (&image.digest, image.tag.as_deref()) {
        (Some(_), _) => "digest",
        (None, Some(tag)) if tag != "latest" => "tag",
        _ => "none",
    }
}

/// The ID of the image a `FROM` names: `image:<registry>/<repository>` ([`ImageReference::canonical`]), so every stage
/// built on it shares it, whatever tag or digest each pins. One whose registry a variable without a default decides
/// ([`ImageReference::registry_unresolved`]) is `image:<name as expanded>`, since no registry can be assumed.
pub fn image_id(image: &ImageReference) -> String {
    if image.registry_unresolved() {
        return format!("image:{}", image.name);
    }
    let (registry, repository) = image.canonical();
    format!("image:{registry}/{repository}")
}

/// The image a `FROM` names: its registry and repository, or only its name when its registry is unresolved. How each
/// stage pins it is on its `builds-on`.
fn image_entity(at: &At, image: &ImageReference) -> Value {
    let data = if image.registry_unresolved() {
        json!({"repository": image.name, "unresolvedRegistry": true})
    } else {
        let (registry, repository) = image.canonical();
        json!({"registry": registry, "repository": repository})
    };
    entity(&image_id(image), "image", &image.name, data, &at.file, at.line)
}

/// How a stage's `FROM` pins its image, the data of its `builds-on`: the reference as written, its tag and digest, its
/// [`pin`], and the variables left unresolved.
fn reference(written: &str, image: &ImageReference) -> Value {
    let mut data = json!({"reference": written, "pin": pin(image)});
    if let Some(tag) = &image.tag {
        data["tag"] = json!(tag);
    }
    if let Some(digest) = &image.digest {
        data["digest"] = json!(digest);
    }
    if !image.unresolved.is_empty() {
        data["unresolved"] = json!(image.unresolved);
    }
    data
}

fn download_entity(download: &Download) -> Value {
    let mut data = json!({"name": download.name, "url": download.url, "checked": download.checked, "via": download.via});
    if let Some(version) = &download.version {
        data["version"] = json!(version);
    }
    if let Some(checksum) = &download.checksum {
        data["checksum"] = json!(checksum);
    }
    let at = &download.at;
    let id = format!("download:{}#{}/{}", at.file, at.stage, download.name);
    entity(&id, "download", &download.name, data, &at.file, at.line)
}

fn package_entity(package: &Package) -> Value {
    let mut data = json!({"manager": package.manager, "name": package.name, "pinned": package.version.is_some()});
    if let Some(version) = &package.version {
        data["version"] = json!(version);
    }
    let at = &package.at;
    let id = format!("package:{}#{}/{}/{}", at.file, at.stage, package.manager, package.name);
    entity(&id, "package", &package.name, data, &at.file, at.line)
}
