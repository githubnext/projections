//! A definition's catalogs (`messages/<locale>.json` in its projection's
//! folder), read with the definition and checked against it
//! ([`artifact::validate_catalog`]).

use anyhow::{Result, anyhow};
use serde_json::{Map, Value};

use super::{Runner, definition_directories, revision::Revision};
use crate::{artifact, layout};

impl Runner {
    /// `definition`'s catalogs in `revision` (`messages/<locale>.json` in its
    /// projection's folder), by locale, checked as [`Runner::scan`] checks
    /// them; `None` when it has none, as a flat, built-in or trial definition
    /// never does. They are recorded with its extractions
    /// (`provenance.definitionCatalogs`), never in its digest.
    pub(super) fn definition_catalogs(&self, revision: &Revision, definition: &Value) -> Result<Option<Value>> {
        let Some((directory, id)) = catalogs_home(revision, definition) else {
            return Ok(None);
        };
        let catalogs = self.read_catalogs(revision, &directory, id, definition)?;
        Ok((!catalogs.is_empty()).then_some(Value::Object(catalogs)))
    }

    /// Checks the catalogs of `file`, the definition of projection `id` in
    /// definition directory `directory`, against it: a definition's catalogs
    /// are part of it. Their error is a [`CatalogFailure`], which
    /// [`invalid_file`] reports at the catalog's file. A flat definition has
    /// none.
    pub(super) fn check_catalogs(
        &self,
        revision: &Revision,
        directory: &str,
        file: &layout::DefinitionFile,
        id: &str,
        definition: &Value,
    ) -> Result<()> {
        if file.layout != layout::Layout::Folder {
            return Ok(());
        }
        self.read_catalogs(revision, directory, id, definition)?;
        Ok(())
    }

    /// Projection `id`'s catalogs in definition directory `directory` of
    /// `revision`, by locale (each file's name without `.json`), each checked
    /// against `definition` as it is recorded: read without following a link,
    /// at most [`artifact::MAX_CATALOG_BYTES`] each, and at most
    /// [`artifact::MAX_CATALOGS`] of them. Only `.json` files directly in the
    /// catalogs' directory are catalogs.
    fn read_catalogs(
        &self,
        revision: &Revision,
        directory: &str,
        id: &str,
        definition: &Value,
    ) -> std::result::Result<Map<String, Value>, CatalogFailure> {
        let folder = layout::catalog_directory(directory, id);
        let failure = |path: &str, text: &str, error: anyhow::Error| CatalogFailure {
            path: path.to_owned(),
            text: text.to_owned(),
            error,
        };
        // A link Git lists as a skipped entry (as on Windows), or a submodule, is no directory of catalogs either.
        if revision.entries.contains_key(&folder) || revision.skipped.contains(&folder) {
            return Err(failure(
                &folder,
                "",
                anyhow!("{folder} must be a directory of catalogs, not a file or a symlink"),
            ));
        }
        let prefix = format!("{folder}/");
        if let Some(path) = revision.skipped.iter().find(|path| is_catalog(&prefix, path)) {
            return Err(failure(
                path,
                "",
                anyhow!("{path} must be a regular file, not a symlink or another special entry"),
            ));
        }
        // The revision's files are sorted, so the catalogs' directory's are together.
        let start = revision.files.partition_point(|path| path.as_str() < prefix.as_str());
        let mut files: Vec<(String, String)> = Vec::new();
        for path in revision.files[start..].iter().take_while(|path| path.starts_with(&prefix)) {
            if !is_catalog(&prefix, path) {
                continue;
            }
            let locale = &path[prefix.len()..path.len() - ".json".len()];
            // Refused as the one past the limit is found, so a folder of many files is never searched whole.
            if files.len() == artifact::MAX_CATALOGS {
                return Err(failure(
                    &folder,
                    "",
                    anyhow!(
                        "{folder} holds more than {} catalogs, the most a definition may have",
                        artifact::MAX_CATALOGS
                    ),
                ));
            }
            if !artifact::is_locale(locale) {
                return Err(failure(
                    path,
                    "",
                    anyhow!("{path} isn't named after a BCP 47 locale tag: a catalog is <locale>.json, such as fr.json or pt-BR.json"),
                ));
            }
            if let Some(preferred) = artifact::preferred_locale(locale) {
                return Err(failure(
                    path,
                    "",
                    anyhow!("{path} is named by a deprecated language code: use {preferred}.json"),
                ));
            }
            if let Some((other, _)) = files.iter().find(|(_, known)| known.eq_ignore_ascii_case(locale)) {
                return Err(failure(
                    path,
                    "",
                    anyhow!("{path} and {other} are catalogs of the same locale: keep one"),
                ));
            }
            if !revision.is_regular(path) {
                return Err(failure(path, "", anyhow!("{path} must be a regular file, not a symlink")));
            }
            files.push((path.clone(), locale.to_owned()));
        }
        if files.is_empty() {
            return Ok(Map::new());
        }
        let paths: Vec<String> = files.iter().map(|(path, _)| path.clone()).collect();
        let contents = self.read_files(revision, &paths, artifact::MAX_CATALOG_BYTES).map_err(|error| {
            // Reported at the catalog that couldn't be read (too large, say), found by reading each on its own.
            let path = paths
                .iter()
                .find(|path| {
                    self.read_files(revision, std::slice::from_ref(*path), artifact::MAX_CATALOG_BYTES)
                        .is_err()
                })
                .unwrap_or(&folder);
            failure(path, "", error)
        })?;
        // A catalog may word a built-in extractor's default noun and phrases, which every extraction records.
        let recorded = artifact::recorded_definition(definition);
        let mut catalogs = Map::new();
        for ((path, locale), raw) in files.into_iter().zip(contents) {
            let text = match String::from_utf8(raw) {
                Ok(text) => text,
                Err(_) => return Err(failure(&path, "", anyhow!("{path} isn't UTF-8 text"))),
            };
            match artifact::parse(&text).and_then(|value| artifact::validate_catalog(&value, &recorded)) {
                Ok(catalog) => {
                    catalogs.insert(locale, catalog);
                }
                Err(error) => return Err(failure(&path, &text, error)),
            }
        }
        Ok(catalogs)
    }
}

/// The definition directory and projection ID whose folder holds
/// `definition`'s catalogs in `revision`, or `None` when it isn't a folder
/// definition there.
fn catalogs_home<'a>(revision: &Revision, definition: &'a Value) -> Option<(String, &'a str)> {
    let id = definition["id"].as_str()?;
    let directory = definition_directories()
        .into_iter()
        .find(|directory| revision.files.binary_search(&layout::folder_definition(directory, id)).is_ok())?;
    Some((directory, id))
}

/// The prefix of every file in `definition`'s catalogs' directory in
/// `revision` (`<folder>/messages/`), whose catalogs ([`is_catalog`]) its
/// digest leaves out even when its extractor declares the folder as a
/// source; `None` when it has no folder there.
pub(super) fn catalogs_prefix(revision: &Revision, definition: &Value) -> Option<String> {
    catalogs_home(revision, definition).map(|(directory, id)| format!("{}/", layout::catalog_directory(&directory, id)))
}

/// Whether `path` is a catalog in the catalogs' directory `prefix` (with its
/// trailing `/`): a `.json` file directly in it, as [`Runner::read_catalogs`]
/// reads. Any other file there is no catalog, and counts as a source.
pub(super) fn is_catalog(prefix: &str, path: &str) -> bool {
    path.strip_prefix(prefix)
        .is_some_and(|name| !name.contains('/') && name.ends_with(".json"))
}

/// A definition's catalog that isn't valid ([`Runner::read_catalogs`]): its
/// file (or the catalogs' directory) and the file's text, where the error's
/// pointer is located, and why.
#[derive(Debug)]
pub(super) struct CatalogFailure {
    path: String,
    text: String,
    error: anyhow::Error,
}

impl std::fmt::Display for CatalogFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {:#}", self.path, self.error)
    }
}

impl std::error::Error for CatalogFailure {}

/// The invalid definition `error` makes of definition file `file`, whose
/// text is `text`: reported at the catalog's file, with its text, when one of
/// its catalogs isn't valid ([`CatalogFailure`]).
pub(super) fn invalid_file(file: &str, text: &str, id: Option<String>, error: &anyhow::Error) -> Value {
    match error.downcast_ref::<CatalogFailure>() {
        Some(failure) => super::definitions::invalid_definition(&failure.path, &failure.text, id, &failure.error),
        None => super::definitions::invalid_definition(file, text, id, error),
    }
}
