//! Stages: the steps that turn a revision's scenarios documents into the extraction. [`defaults`] is the
//! `renderer-scenarios` built-in, made from the factories here; an extension is the defaults with stages of its own put
//! before or after a named one, or one replaced.

use crate::{Catalog, Options};
use projections_extractor_sdk::pipeline;

/// Selects the documents to read ([`files`], [`Catalog::files`]).
pub const STAGE_FILES: &str = "renderer-scenarios/files";
/// Reads each document with its scenarios, their extractions and comparisons ([`documents`], [`Catalog::documents`]).
pub const STAGE_DOCUMENTS: &str = "renderer-scenarios/documents";
/// Draws each document and the scenarios it lists ([`entities`], [`Catalog::entities`], [`Catalog::relationships`]).
pub const STAGE_ENTITIES: &str = "renderer-scenarios/entities";

/// The family of [`Catalog`]s, whatever context they borrow.
pub enum Catalogs {}

impl pipeline::State for Catalogs {
    type At<'c> = Catalog<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Catalogs>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Catalogs>;

/// The files stage ([`STAGE_FILES`]): the revision's files `options` select ([`Options`], read and checked by
/// [`crate::options()`]).
pub fn files(options: Options) -> Stage {
    Stage::new(STAGE_FILES, move |catalog| catalog.select_files(&options))
}

/// The documents stage ([`STAGE_DOCUMENTS`]): each document read with its scenarios, their extractions and comparisons.
pub fn documents() -> Stage {
    Stage::new(STAGE_DOCUMENTS, |catalog| catalog.read_documents())
}

/// The entities stage ([`STAGE_ENTITIES`]): each document and the scenarios it lists.
pub fn entities() -> Stage {
    Stage::new(STAGE_ENTITIES, |catalog| catalog.draw())
}

/// The `renderer-scenarios` built-in: its stages, in order, the files stage given [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![files(options.clone()), documents(), entities()])
}
