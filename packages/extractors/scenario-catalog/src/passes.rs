//! Passes: the steps that turn a revision's scenarios documents into the extraction. [`defaults`] is the
//! `renderer-scenarios` built-in; an extension is the defaults with passes of its own put before or after a named one,
//! or one replaced.

use crate::Catalog;
use projections_extractor_sdk::passes;

/// Reads the definition's inputs ([`Catalog::options`]).
pub const PASS_OPTIONS: &str = "options";
/// Selects the documents to read ([`Catalog::files`]).
pub const PASS_FILES: &str = "files";
/// Reads each document with its scenarios, their extractions and comparisons ([`Catalog::documents`]).
pub const PASS_DOCUMENTS: &str = "documents";
/// Draws each document and the scenarios it lists ([`Catalog::entities`], [`Catalog::relationships`]).
pub const PASS_ENTITIES: &str = "entities";

/// The family of [`Catalog`]s, whatever context they borrow.
pub enum Catalogs {}

impl passes::State for Catalogs {
    type At<'c> = Catalog<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<Catalogs>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<Catalogs>;

/// The `renderer-scenarios` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_OPTIONS, |catalog| catalog.read_options()),
        Pass::new(PASS_FILES, |catalog| catalog.select_files()),
        Pass::new(PASS_DOCUMENTS, |catalog| catalog.read_documents()),
        Pass::new(PASS_ENTITIES, |catalog| catalog.draw()),
    ])
}
