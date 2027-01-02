//! Where a projection's files are in a definition directory (`.github/projections`
//! or `.projections`). Each projection is a folder named after its ID, holding
//! its definition under a fixed name, as `.github/actions/<name>/action.yml` and
//! `.github/skills/<name>/SKILL.md` do:
//!
//! ```text
//! .github/projections/<id>/
//!   projection.json        the definition; its `id` is the folder's name
//!   rules.yaml             structural rules
//!   rules.test.yaml        their tests
//!   comparator.yaml        a custom comparator, which the definition names
//!   comparator.test.yaml   its tests
//!   messages/<locale>.json its catalogs: the definition's words in each language
//!   ...                    the projection's own code, scenarios and fixtures
//! ```
//!
//! The flat layout that came before (`<id>.json`, `<id>.rules.yaml` and
//! `<id>.rules.test.yaml` side by side in the definition directory) is no
//! longer read: each `.json` file directly in a definition directory is an
//! invalid definition that says how `projections migrate` moves it into its
//! folder, so a definition left behind is never silently ignored.

use std::path::{Path, PathBuf};

/// A projection folder's definition file.
pub const DEFINITION: &str = "projection.json";
/// A projection folder's rules file, and the other extension it may have.
pub const RULES: [&str; 2] = ["rules.yaml", "rules.yml"];
/// A projection folder's rule tests file, and the other extension it may have.
pub const RULE_TESTS: [&str; 2] = ["rules.test.yaml", "rules.test.yml"];
/// A projection folder's custom comparator file, which its definition names.
pub const COMPARATOR: &str = "comparator.yaml";
/// The tests beside [`COMPARATOR`].
pub const COMPARATOR_TESTS: &str = "comparator.test.yaml";
/// A projection folder's directory of catalogs, one `<locale>.json` per language
/// ([`crate::artifact::validate_catalog`]).
pub const MESSAGES: &str = "messages";
/// The command that moves flat projections into their folders.
pub const MIGRATE: &str = "projections migrate";

/// How a definition file is laid out in its definition directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layout {
    /// `<id>/projection.json`: the canonical layout.
    Folder,
    /// `<name>.json` directly in the definition directory: the flat layout, no
    /// longer read, so always an invalid definition ([`flat_error`]).
    Flat,
}

/// A definition file in a definition directory, repository-relative.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DefinitionFile {
    pub layout: Layout,
    pub path: String,
    /// The folder's name, the projection's ID, for [`Layout::Folder`].
    pub folder: Option<String>,
}

/// What `name`, a `/`-separated path relative to a definition directory, is:
/// a folder's definition (`<id>/projection.json`), a flat definition (a `.json`
/// file directly in it other than the environment file) or neither.
pub fn classify(name: &str) -> Option<(Layout, Option<&str>)> {
    match name.split_once('/') {
        Some((folder, DEFINITION)) if !folder.is_empty() => Some((Layout::Folder, Some(folder))),
        Some(_) => None,
        None if name.ends_with(".json") && name != crate::environment::FILE => Some((Layout::Flat, None)),
        None => None,
    }
}

/// The definition files among `files` (repository-relative) in `directory`
/// (a repository-relative definition directory): folders first, then flat
/// ones, each sorted by path.
pub fn definition_files<'a>(directory: &str, files: impl IntoIterator<Item = &'a String>) -> Vec<DefinitionFile> {
    let prefix = format!("{directory}/");
    let mut found: Vec<DefinitionFile> = files
        .into_iter()
        .filter_map(|file| {
            let (layout, folder) = classify(file.strip_prefix(&prefix)?)?;
            Some(DefinitionFile {
                layout,
                path: file.clone(),
                folder: folder.map(str::to_owned),
            })
        })
        .collect();
    found.sort();
    found
}

/// The definition files in `directory` (relative to `root`) on disk, as
/// [`definition_files`] finds them in a revision. A directory that can't be
/// read has none.
pub fn definition_files_on_disk(root: &Path, directory: &str) -> Vec<(PathBuf, Layout)> {
    let base = root.join(directory);
    let Ok(entries) = std::fs::read_dir(&base) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(kind) = entry.file_type() else { continue };
        // A symlink is listed as what its name says it is, so whoever reads it refuses it rather than missing it.
        let file = entry.path().join(DEFINITION);
        if (kind.is_dir() || kind.is_symlink()) && std::fs::symlink_metadata(&file).is_ok() {
            found.push((Layout::Folder, file));
        } else if !kind.is_dir() && classify(&name).is_some() {
            found.push((Layout::Flat, entry.path()));
        }
    }
    found.sort();
    found.into_iter().map(|(layout, path)| (path, layout)).collect()
}

/// A folder definition's catalogs' directory (`directory`) and each `.json`
/// file directly in it, on disk: what the working tree's watcher fingerprints,
/// so editing, adding or removing a catalog is a change to its definition. Links are never followed, as the catalog reader
/// refuses them: a linked directory gives nothing, and a linked file isn't
/// listed (its replacing a catalog still changes the list).
pub fn catalog_files_on_disk(directory: &Path) -> Vec<PathBuf> {
    let is_directory = std::fs::symlink_metadata(directory).is_ok_and(|metadata| metadata.file_type().is_dir());
    if !is_directory {
        return Vec::new();
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(directory)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "json"))
        .collect();
    files.sort();
    files.insert(0, directory.to_path_buf());
    files
}

/// Projection `id`'s definition file in `directory` in the folder layout.
pub fn folder_definition(directory: &str, id: &str) -> String {
    format!("{directory}/{id}/{DEFINITION}")
}

/// Projection `id`'s directory of catalogs in `directory`, beside its folder's definition.
pub fn catalog_directory(directory: &str, id: &str) -> String {
    format!("{directory}/{id}/{MESSAGES}")
}

/// Every file in its folder in `directory` that may hold projection `id`'s
/// rules or their tests.
pub fn rules_candidates(directory: &str, id: &str) -> Vec<String> {
    RULES
        .iter()
        .chain(&RULE_TESTS)
        .map(|name| format!("{directory}/{id}/{name}"))
        .collect()
}

/// Whether `path` is a rules tests file: `rules.test.yaml` (or `.yml`).
pub fn is_rule_tests(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    RULE_TESTS.contains(&name)
}

/// The rules file a rules tests file tests: beside it, without `.test`.
pub fn rules_for_tests(path: &str) -> String {
    match path.rfind("rules.test.") {
        Some(at) => format!("{}rules.{}", &path[..at], &path[at + "rules.test.".len()..]),
        None => path.to_owned(),
    }
}

/// The tests file beside a rules file: `rules.test.yaml` for `rules.yaml`.
pub fn tests_for_rules(path: &str) -> String {
    match path.rfind("rules.") {
        Some(at) => format!("{}rules.test.{}", &path[..at], &path[at + "rules.".len()..]),
        None => path.to_owned(),
    }
}

/// Whether `path` is a comparator file worth offering every projection: one
/// named `<name>.comparator.yaml`, or a projection folder's `comparator.yaml`
/// (a file of that bare name elsewhere may be anything).
pub fn is_listed_comparator(path: &str) -> bool {
    if !projections_comparator_runtime::is_comparator_file(path) {
        return false;
    }
    let mut parts = path.rsplit('/');
    let name = parts.next().unwrap_or(path);
    if name.contains(".comparator.") {
        return true;
    }
    let _folder = parts.next();
    let rest: Vec<&str> = parts.collect();
    let directory: Vec<&str> = rest.into_iter().rev().collect();
    let directory = directory.join("/");
    crate::project::DIRECTORIES
        .iter()
        .any(|known| directory == *known || directory.ends_with(&format!("/{known}")))
}

/// Why `init` and `adopt` can't write projection `id`'s folder in the working tree at `root`: a file in the flat
/// layout, in either of the project's definition directories, still defines it (by the ID it declares, else by its
/// name). It says how to move the file, or, when a folder in either definition directory already defines the
/// projection, to delete it ([`flat_error`]).
pub fn flat_file_in_the_way(root: &Path, id: &str) -> Option<String> {
    let directories = crate::project::directories();
    for directory in &directories {
        for (path, layout) in definition_files_on_disk(root, directory) {
            if layout != Layout::Flat {
                continue;
            }
            let stem = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
            let declared = crate::runtime::read_regular(&path, 1024 * 1024)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
                .and_then(|value| value["id"].as_str().filter(|declared| !declared.is_empty()).map(str::to_owned))
                .unwrap_or(stem);
            if declared != id {
                continue;
            }
            let Ok(relative) = path.strip_prefix(root) else {
                continue;
            };
            let flat = relative.to_string_lossy().replace('\\', "/");
            let existing = directories
                .iter()
                .map(|candidate| folder_definition(candidate, id))
                .find(|folder| std::fs::symlink_metadata(root.join(folder)).is_ok());
            return Some(match existing {
                Some(folder) => flat_error(&flat, &folder, true),
                None => flat_error(&flat, &folder_definition(directory, id), false),
            });
        }
    }
    None
}

/// Why a definition file at `path` in the flat layout is invalid, and how to move it to `destination`, its
/// projection's folder's definition: with `projections migrate` or, when that folder already defines the projection,
/// by hand.
pub fn flat_error(path: &str, destination: &str, folder_exists: bool) -> String {
    let unread = format!("{path} is in the flat projection layout, which Projections no longer reads");
    if folder_exists {
        format!("{unread}, and {destination} already defines its projection: delete {path}, or move what it holds into that folder")
    } else {
        format!("{unread}: run `{MIGRATE}` to move it, with its rules and comparator files, into its projection's folder, as {destination}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_are_classified_by_where_they_are() {
        assert_eq!(classify("map/projection.json"), Some((Layout::Folder, Some("map"))));
        assert_eq!(classify("map.json"), Some((Layout::Flat, None)));
        assert_eq!(classify("environment.json"), None);
        assert_eq!(classify("map/renderer/package.json"), None);
        assert_eq!(classify("map/tsconfig.json"), None);
        assert_eq!(classify("map.rules.yaml"), None);
        assert_eq!(classify("/projection.json"), None);
    }

    #[test]
    fn definition_files_list_folders_before_flat_files() {
        let files: Vec<String> = [
            ".github/projections/a.json",
            ".github/projections/b/projection.json",
            ".github/projections/b/extract.mjs",
            ".github/projections/environment.json",
            "elsewhere/c/projection.json",
        ]
        .map(str::to_owned)
        .into();
        let found = definition_files(".github/projections", &files);
        let paths: Vec<(&str, Layout)> = found.iter().map(|file| (file.path.as_str(), file.layout)).collect();
        assert_eq!(
            paths,
            [
                (".github/projections/b/projection.json", Layout::Folder),
                (".github/projections/a.json", Layout::Flat)
            ]
        );
        assert_eq!(found[0].folder.as_deref(), Some("b"));
    }

    #[test]
    fn rules_and_their_tests_pair_in_a_folder() {
        assert!(is_rule_tests("d/map/rules.test.yaml"));
        assert!(is_rule_tests("d/map/rules.test.yml"));
        assert!(!is_rule_tests("d/map/rules.yaml"));
        assert!(!is_rule_tests("d/map.rules.test.yaml"));
        assert_eq!(rules_for_tests("d/map/rules.test.yaml"), "d/map/rules.yaml");
        assert_eq!(tests_for_rules("d/map/rules.yml"), "d/map/rules.test.yml");
        assert_eq!(
            rules_candidates("d", "map"),
            [
                "d/map/rules.yaml",
                "d/map/rules.yml",
                "d/map/rules.test.yaml",
                "d/map/rules.test.yml"
            ]
        );
    }

    #[test]
    fn bare_comparator_files_are_listed_only_in_projection_folders() {
        assert!(is_listed_comparator("tools/order.comparator.yaml"));
        assert!(is_listed_comparator(".github/projections/map/comparator.yaml"));
        assert!(is_listed_comparator("opensource/.projections/map/comparator.yml"));
        assert!(!is_listed_comparator("config/comparator.yaml"));
        assert!(!is_listed_comparator("comparator.yaml"));
    }

    #[test]
    fn a_flat_file_says_how_to_move_it_into_its_folder() {
        let destination = ".github/projections/map/projection.json";
        let error = flat_error(".github/projections/map.json", destination, false);
        assert!(error.contains("`projections migrate`"), "{error}");
        assert!(error.ends_with(destination), "{error}");
        let error = flat_error(".github/projections/map.json", destination, true);
        assert!(!error.contains("projections migrate"), "{error}");
        assert!(error.contains("delete .github/projections/map.json"), "{error}");
    }
}
