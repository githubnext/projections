//! Stages: the steps that turn a revision's scenarios documents into the extraction. [`defaults`] is the
//! `renderer-scenarios` built-in; an extension is the defaults with stages of its own put before or after a named one,
//! or one replaced.

use crate::Catalog;
use projections_extractor_sdk::pipeline;

/// Reads the definition's inputs ([`Catalog::options`]).
pub const STAGE_OPTIONS: &str = "renderer-scenarios/options";
/// Selects the documents to read ([`Catalog::files`]).
pub const STAGE_FILES: &str = "renderer-scenarios/files";
/// Reads each document with its scenarios, their extractions and comparisons ([`Catalog::documents`]).
pub const STAGE_DOCUMENTS: &str = "renderer-scenarios/documents";
/// Draws each document and the scenarios it lists ([`Catalog::entities`], [`Catalog::relationships`]).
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

/// The `renderer-scenarios` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_OPTIONS, |catalog| catalog.read_options()),
        Stage::new(STAGE_FILES, |catalog| catalog.select_files()),
        Stage::new(STAGE_DOCUMENTS, |catalog| catalog.read_documents()),
        Stage::new(STAGE_ENTITIES, |catalog| catalog.draw()),
    ])
}
