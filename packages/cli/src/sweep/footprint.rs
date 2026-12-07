//! What a projection reads, as far as a sweep can tell without extracting it: its `execution.scope`, else its
//! relevance hints, else anywhere.

use super::sample::within;
use serde_json::Value;

/// What a projection reads, relative to the repository, as far as a sweep can tell without extracting it.
#[derive(Clone, Debug)]
pub enum Footprint {
    /// Its `execution.scope`: all its extractor is given, so a change that touches none of these can't change it.
    Scope(Vec<String>),
    /// Its relevance hints: the files that likely change it, though it may read others.
    Hints(globset::GlobSet),
    /// It may read anywhere: every change touches it.
    Anywhere,
}

impl Footprint {
    /// Whether a change of `files` touches it.
    pub fn touched(&self, files: &[String]) -> bool {
        match self {
            Self::Scope(paths) => files.iter().any(|file| paths.iter().any(|path| within(file, path))),
            // A hint naming a directory holds everything in it.
            Self::Hints(hints) => files
                .iter()
                .any(|file| hints.is_match(file) || file.match_indices('/').any(|(at, _)| hints.is_match(&file[..at]))),
            Self::Anywhere => true,
        }
    }
}

/// What a projection of `definition` reads ([`Footprint`]): its `execution.scope`; else its relevance hints, the
/// definition's `relevance` or, without it, its built-in extractor's default for its inputs
/// ([`crate::extractors::relevance`]); else anywhere. Hints that leave the repository name nothing in it (so hints
/// that all do are touched by no change), and one that holds the whole repository is no hint.
pub fn footprint(definition: &Value) -> Footprint {
    if let Some(scope) = crate::runtime::definition_scope(definition) {
        return scope
            .iter()
            .map(|path| crate::project::resolve(path).ok())
            .collect::<Option<Vec<String>>>()
            .map_or(Footprint::Anywhere, Footprint::Scope);
    }
    let hints = match definition["relevance"].as_array() {
        Some(hints) => hints.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
        None => crate::extractors::relevance(definition),
    };
    if hints.is_empty() {
        return Footprint::Anywhere;
    }
    // Hints that all leave the repository still hint: no change in it touches them.
    let hints: Vec<String> = hints.iter().filter_map(|hint| crate::project::resolve(hint).ok()).collect();
    if hints.iter().any(|hint| hint.is_empty() || hint == "**") {
        return Footprint::Anywhere;
    }
    let mut set = globset::GlobSetBuilder::new();
    for hint in &hints {
        // A hint that isn't a glob names nothing; the definition's validation says why.
        if let Ok(glob) = globset::GlobBuilder::new(hint).literal_separator(true).build() {
            set.add(glob);
        }
    }
    set.build().map_or(Footprint::Anywhere, Footprint::Hints)
}
