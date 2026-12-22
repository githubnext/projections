//! The built-in's recognizers: pure functions from a read [`Containerfile`] to the [`Fact`]s it states. None reads a
//! file, the network or a process; a team's recognizer for its own idiom is a function of the same shape, made a stage
//! with [`crate::recognizer`].

mod downloads;
mod packages;

pub use downloads::{add_checksums, curl_downloads, download_name, url_version};
pub use packages::{apk_packages, apt_packages};

use crate::image::{At, Fact};
use crate::model::{BuildStage, Containerfile, Instruction};

/// Each stage of `file` with each of its instructions.
pub fn instructions(file: &Containerfile) -> impl Iterator<Item = (&BuildStage, &Instruction)> {
    file.stages
        .iter()
        .flat_map(|stage| stage.instructions.iter().map(move |instruction| (stage, instruction)))
}

/// Each stage's `FROM`: an image, or an earlier stage of the file; `scratch` is neither.
pub fn base_images(file: &Containerfile) -> Vec<Fact> {
    let mut facts = vec![];
    for stage in &file.stages {
        let at = At::new(file, stage, stage.from.line);
        let image = &stage.from.image;
        let earlier = file.stages[..stage.index]
            .iter()
            .find(|earlier| earlier.name.as_deref() == Some(image.name.as_str()));
        if let (Some(earlier), None, None) = (earlier, &image.tag, &image.digest) {
            facts.push(Fact::BuildsOnStage { at, stage: earlier.key() });
        } else if image.name != "scratch" {
            let written = stage.from.written.clone();
            facts.push(Fact::BaseImage {
                at,
                written,
                image: image.clone(),
            });
        }
    }
    facts
}

/// Each `COPY --from` (and `ADD --from`) that names an earlier stage, by name or index.
pub fn copies(file: &Containerfile) -> Vec<Fact> {
    let mut facts = vec![];
    for (stage, instruction) in instructions(file) {
        let Some(from) = instruction.flag("from") else { continue };
        let earlier = file.stages[..stage.index]
            .iter()
            .find(|earlier| earlier.name.as_deref() == Some(from) || earlier.index.to_string() == from);
        if let Some(earlier) = earlier {
            facts.push(Fact::CopiesFrom {
                at: At::new(file, stage, instruction.line),
                stage: earlier.key(),
            });
        }
    }
    facts
}
