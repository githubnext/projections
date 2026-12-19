//! Passes: the steps that turn a revision's files into the extraction. [`defaults`] is the `repository-map` built-in;
//! an extension is the defaults with passes of its own put before or after a named one, or one replaced.

use crate::Layout;
use projections_extractor_sdk::passes;

/// Reads the definition's inputs and entity limit ([`Layout::options`]).
pub const PASS_OPTIONS: &str = "options";
/// Selects the files to map, each with its size and whether it's a symlink ([`Layout::files`]).
pub const PASS_FILES: &str = "files";
/// Counts each text file's lines, when `inputs.lines` asks ([`crate::File::lines`]).
pub const PASS_LINES: &str = "lines";
/// Draws the directories and files, each inside its parent ([`Layout::entities`], [`Layout::relationships`]).
pub const PASS_TREE: &str = "tree";

/// The family of [`Layout`]s, whatever context they borrow.
pub enum Layouts {}

impl passes::State for Layouts {
    type At<'c> = Layout<'c>;
}

/// One named step of a composition.
pub type Pass = passes::Pass<Layouts>;

/// An ordered composition: one naming a pass it lacks, or with two passes of one name, fails before any pass runs.
pub type Passes = passes::Passes<Layouts>;

/// The `repository-map` built-in: its passes, in order.
pub fn defaults() -> Passes {
    Passes::from(vec![
        Pass::new(PASS_OPTIONS, |layout| layout.read_options()),
        Pass::new(PASS_FILES, |layout| layout.select_files()),
        Pass::new(PASS_LINES, |layout| layout.count_lines()),
        Pass::new(PASS_TREE, |layout| layout.draw()),
    ])
}
