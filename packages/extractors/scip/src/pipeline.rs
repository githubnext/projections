//! Stages: the steps that turn a revision's SCIP index into the extraction. [`defaults`] is the `scip-file-references`
//! built-in; an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::{Database, Options, Source};
use projections_extractor_sdk::pipeline;

/// Reads the index `inputs.index` names, or runs `inputs.indexer` (with trust).
pub const STAGE_INDEX: &str = "scip-file-references/index";
/// Keeps each document of a file the revision has, by its repository-relative path.
pub const STAGE_DOCUMENTS: &str = "scip-file-references/documents";
/// Finds the files that define each symbol.
pub const STAGE_DEFINITIONS: &str = "scip-file-references/definitions";
/// Connects each file to the files whose definitions it refers to.
pub const STAGE_REFERENCES: &str = "scip-file-references/references";
/// Draws the connected files and their references.
pub const STAGE_GRAPH: &str = "scip-file-references/graph";

/// Once given, the index is read, or known to be absent at the revision ([`index`] gives it).
pub const GUARANTEE_INDEX_READ: &str = "scip-file-references/guarantee/index-read";
/// Once given, each document of a file the revision has is kept, by its repository-relative path ([`documents`] gives
/// it).
pub const GUARANTEE_DOCUMENTS_READ: &str = "scip-file-references/guarantee/documents-read";
/// Once given, the files that define each symbol are found ([`definitions`] gives it).
pub const GUARANTEE_DEFINITIONS_FOUND: &str = "scip-file-references/guarantee/definitions-found";
/// Once given, each file's connections to the files whose definitions it refers to are found ([`references`] gives
/// it).
pub const GUARANTEE_REFERENCES_FOUND: &str = "scip-file-references/guarantee/references-found";
/// Once given, the connected files and their references are drawn ([`graph`] gives it, checked: there are as many
/// relationships as connections, at least).
pub const GUARANTEE_GRAPH_DRAWN: &str = "scip-file-references/guarantee/graph-drawn";

/// The family of [`Database`]s, whatever context they borrow.
pub enum Databases {}

impl pipeline::State for Databases {
    type At<'c> = Database<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Databases>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Databases>;

/// What a stage promises the stages after it (decision 0231).
pub type Guarantee = pipeline::Guarantee<Databases>;

/// The built-in's guarantees, each with its check where it has one: what an extension's stage gives, in place of the
/// built-in's or not, to keep its promise.
pub fn guarantees() -> Vec<Guarantee> {
    vec![
        Guarantee::from_value(GUARANTEE_INDEX_READ),
        Guarantee::from_value(GUARANTEE_DOCUMENTS_READ),
        Guarantee::from_value(GUARANTEE_DEFINITIONS_FOUND),
        Guarantee::from_value(GUARANTEE_REFERENCES_FOUND),
        Guarantee::from_value(GUARANTEE_GRAPH_DRAWN)
            .checked(|database: &Database| database.relationships.len() >= database.connections.len()),
    ]
}

/// The built-in's guarantee whose value is `value`, with its check.
fn guarantee(value: &str) -> Guarantee {
    let found = guarantees().into_iter().find(|guarantee| guarantee.value() == value);
    found.unwrap_or_else(|| Guarantee::from_value(value))
}

/// The index stage ([`STAGE_INDEX`]): the index `source` names, or the one its indexer writes in `root` ([`Options`]).
pub fn index(root: String, source: Option<Source>) -> Stage {
    Stage::new(STAGE_INDEX, move |database| database.read_index(&root, source.as_ref())).gives(&guarantee(GUARANTEE_INDEX_READ))
}

/// The documents stage ([`STAGE_DOCUMENTS`]): each document's occurrences, its path relative to `root`
/// ([`Options::root`]).
pub fn documents(root: String) -> Stage {
    Stage::new(STAGE_DOCUMENTS, move |database| database.read_documents(&root))
        .needs(&guarantee(GUARANTEE_INDEX_READ))
        .gives(&guarantee(GUARANTEE_DOCUMENTS_READ))
}

/// The definitions stage ([`STAGE_DEFINITIONS`]): the files that define each symbol.
pub fn definitions() -> Stage {
    Stage::new(STAGE_DEFINITIONS, |database| database.find_definitions())
        .needs(&guarantee(GUARANTEE_DOCUMENTS_READ))
        .gives(&guarantee(GUARANTEE_DEFINITIONS_FOUND))
}

/// The references stage ([`STAGE_REFERENCES`]): each file's connections to the files whose definitions it refers to.
pub fn references() -> Stage {
    Stage::new(STAGE_REFERENCES, |database| database.find_references())
        .needs(&guarantee(GUARANTEE_DEFINITIONS_FOUND))
        .gives(&guarantee(GUARANTEE_REFERENCES_FOUND))
}

/// The graph stage ([`STAGE_GRAPH`]): the files and their connections.
pub fn graph() -> Stage {
    Stage::new(STAGE_GRAPH, |database| database.draw())
        .needs(&guarantee(GUARANTEE_REFERENCES_FOUND))
        .gives(&guarantee(GUARANTEE_GRAPH_DRAWN))
}

/// The `scip-file-references` built-in: its stages, in order, the index and documents stages given [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        index(options.root.clone(), options.source.clone()),
        documents(options.root.clone()),
        definitions(),
        references(),
        graph(),
    ])
}
