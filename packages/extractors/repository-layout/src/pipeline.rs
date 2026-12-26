//! Stages: the steps that turn a revision's files into the extraction. [`defaults`] is the `repository-map` built-in,
//! made from the factories here; an extension is the defaults with stages of its own put before or after a named one,
//! or one replaced.

use crate::{Layout, Options};
use projections_extractor_sdk::pipeline;
use regex::Regex;

/// Selects the files to map, each with its size and whether it's a symlink ([`files`], [`Layout::files`]).
pub const STAGE_FILES: &str = "repository-map/files";
/// Counts each text file's lines, when `inputs.lines` asks ([`lines`], [`crate::File::lines`]).
pub const STAGE_LINES: &str = "repository-map/lines";
/// Draws the directories and files, each inside its parent ([`tree`], [`Layout::entities`], [`Layout::relationships`]).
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

/// The files stage ([`STAGE_FILES`]): the revision's files the globs `include` and `exclude` select
/// ([`Options::include`], [`Options::exclude`]), each with its size.
pub fn files(include: Vec<Regex>, exclude: Vec<Regex>) -> Stage {
    Stage::new(STAGE_FILES, move |layout| layout.select_files(&include, &exclude))
}

/// The lines stage ([`STAGE_LINES`]): each text file's lines, when `count` asks ([`Options::lines`]), up to the file
/// that takes the map past the entity `limit` ([`Options::limit`]).
pub fn lines(count: bool, limit: usize) -> Stage {
    Stage::new(STAGE_LINES, move |layout| layout.count_lines(count, limit))
}

/// The tree stage ([`STAGE_TREE`]): the directories and files, each inside its parent, failing past the entity `limit`
/// ([`Options::limit`]).
pub fn tree(limit: usize) -> Stage {
    Stage::new(STAGE_TREE, move |layout| layout.draw(limit))
}

/// The `repository-map` built-in: its stages, in order, each given its part of [`Options`].
pub fn defaults(options: &Options) -> Pipeline {
    Pipeline::from(vec![
        files(options.include.clone(), options.exclude.clone()),
        lines(options.lines, options.limit),
        tree(options.limit),
    ])
}
