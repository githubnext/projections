//! Stages: the steps that turn a revision's files into the extraction. [`defaults`] is the `repository-map` built-in;
//! an extension is the defaults with stages of its own put before or after a named one, or one replaced.

use crate::Layout;
use projections_extractor_sdk::pipeline;

/// Reads the definition's inputs and entity limit ([`Layout::options`]).
pub const STAGE_OPTIONS: &str = "repository-map/options";
/// Selects the files to map, each with its size and whether it's a symlink ([`Layout::files`]).
pub const STAGE_FILES: &str = "repository-map/files";
/// Counts each text file's lines, when `inputs.lines` asks ([`crate::File::lines`]).
pub const STAGE_LINES: &str = "repository-map/lines";
/// Draws the directories and files, each inside its parent ([`Layout::entities`], [`Layout::relationships`]).
pub const STAGE_TREE: &str = "repository-map/tree";

/// The family of [`Layout`]s, whatever context they borrow.
pub enum Layouts {}

impl pipeline::State for Layouts {
    type At<'c> = Layout<'c>;
}

/// One named step of a composition.
pub type Stage = pipeline::Stage<Layouts>;

/// An ordered composition: one naming a stage it lacks, or with two stages of one name, fails before any stage runs.
pub type Pipeline = pipeline::Pipeline<Layouts>;

/// The `repository-map` built-in: its stages, in order.
pub fn defaults() -> Pipeline {
    Pipeline::from(vec![
        Stage::new(STAGE_OPTIONS, |layout| layout.read_options()),
        Stage::new(STAGE_FILES, |layout| layout.select_files()),
        Stage::new(STAGE_LINES, |layout| layout.count_lines()),
        Stage::new(STAGE_TREE, |layout| layout.draw()),
    ])
}
