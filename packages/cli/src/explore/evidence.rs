//! Detected files that only suggest a framework: explore proposes the extractor
//! only once the project shows the framework itself.

use std::path::Path;

/// Whether the project in the repository at `root`, whose files are `files`
/// (relative to it), lacks the framework `extractor` needs, though its
/// detection patterns `matched` (pattern, file).
pub(super) fn lacking(extractor: &str, root: &Path, files: &[String], matched: &[(&str, &String)]) -> bool {
    super::django::excluded(extractor, root, files)
        || super::spring::excluded(extractor, root, files, matched)
        || super::terraform::excluded(extractor, root, files)
        || super::nestjs::excluded(extractor, root, files, matched)
}
