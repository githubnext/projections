//! Files a newer Projections wrote, told apart from broken or missing ones, so this CLI says to upgrade rather than
//! report no projections or a validation error.
//!
//! What a later release may change, and how this CLI recognizes it:
//!
//! - **The definition format.** A definition whose `$schema` names a later version of the definition schema
//!   (`https://schemas.projections.githubnext.com/definition/v1.json`, say) is in a format this CLI doesn't read. A
//!   release that changes the format writes that `$schema` into the definitions it creates.
//! - **The layout.** A projection keeps its own folder named after its ID, and its definition is that folder's
//!   `projection.<extension>`. Any such file other than [`crate::layout::DEFINITION`], in a folder without one, is a
//!   later layout's definition.
//! - **The environment file's version.** `environment.json` with a `version` above [`ENVIRONMENT_VERSION`].
//!
//! Each is reported as the definition file (or environment) being from a newer Projections, with how to upgrade. A
//! definition directory that holds projection folders but no definition this CLI recognizes is only warned of
//! ([`warn_unrecognized`]), since such a folder may also be one somebody hasn't finished.

use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

use serde_json::Value;

/// The newest definition format this CLI reads (`definition/v0.json`).
pub const DEFINITION_VERSION: u64 = 0;

/// The newest environment file version this CLI reads.
pub const ENVIRONMENT_VERSION: u64 = 0;

/// The definition schema's URL up to its version.
const DEFINITION_SCHEMA_PREFIX: &str = "https://schemas.projections.githubnext.com/definition/v";

/// The definition schema's URL after its version.
const DEFINITION_SCHEMA_SUFFIX: &str = ".json";

/// The stem a projection folder's definition file has, in this layout and the layouts after it.
const DEFINITION_STEM: &str = "projection.";

/// The release asset that holds this platform's CLI, as the install guide names it.
fn asset() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Some("gh-projections-darwin-arm64"),
        ("macos", "x86_64") => Some("gh-projections-darwin-amd64"),
        ("linux", "x86_64") => Some("gh-projections-linux-amd64"),
        ("linux", "aarch64") => Some("gh-projections-linux-arm64"),
        ("windows", "x86_64") => Some("gh-projections-windows-amd64.exe"),
        ("windows", "aarch64") => Some("gh-projections-windows-arm64.exe"),
        _ => None,
    }
}

/// How to upgrade the CLI: download this platform's latest release, then verify and install it as the install guide
/// says.
pub fn upgrade() -> String {
    let guide = format!("{}docs/agents/install.md", crate::docs::DOCS_BASE);
    match asset() {
        Some(asset) => format!(
            "download {asset}, its .sha256 and its .sigstore.json from the latest release at https://github.com/githubnext/projections/releases, then verify it and put it on PATH as projections, as {guide} says"
        ),
        None => format!("install the latest release as {guide} says"),
    }
}

/// The definition format a definition's `$schema` names, when it names the definition schema.
pub fn declared_version(definition: &Value) -> Option<u64> {
    definition["$schema"]
        .as_str()?
        .strip_prefix(DEFINITION_SCHEMA_PREFIX)?
        .strip_suffix(DEFINITION_SCHEMA_SUFFIX)?
        .parse()
        .ok()
}

/// Why the definition at `path` can't be read, when its `$schema` names a format later than this CLI reads.
pub fn newer_definition(path: &str, definition: &Value) -> Option<String> {
    let version = declared_version(definition).filter(|version| *version > DEFINITION_VERSION)?;
    Some(format!(
        "{path} is a projection definition in a newer format (definition v{version}) than this Projections CLI ({}) reads (up to v{DEFINITION_VERSION}): this repository uses a newer version of Projections. Upgrade the CLI: {}",
        crate::VERSION,
        upgrade()
    ))
}

/// `definition`, unless its `$schema` names a format later than this CLI reads: then why it can't be read.
pub fn readable_definition<'a>(path: &str, definition: &'a Value) -> anyhow::Result<&'a Value> {
    match newer_definition(path, definition) {
        Some(newer) => Err(anyhow::anyhow!(newer)),
        None => Ok(definition),
    }
}

/// The projection folder a file in a definition directory (`name`, relative to it) is a later layout's definition
/// of: `<folder>/projection.<extension>` other than this layout's `projection.json`.
pub fn newer_layout_folder(name: &str) -> Option<&str> {
    let (folder, file) = name.split_once('/')?;
    (!folder.is_empty() && file != crate::layout::DEFINITION && file.starts_with(DEFINITION_STEM) && !file.contains('/')).then_some(folder)
}

/// The later layout's definition files among `files` (repository-relative) in `directory`: `(path, folder)`, the first
/// of each folder that has no [`crate::layout::DEFINITION`].
pub fn newer_layout_files(directory: &str, files: &[String]) -> Vec<(String, String)> {
    let prefix = format!("{directory}/");
    let mut found: Vec<(String, String)> = Vec::new();
    for file in files {
        let Some(folder) = file.strip_prefix(&prefix).and_then(newer_layout_folder) else {
            continue;
        };
        let defined = crate::layout::folder_definition(directory, folder);
        if files.contains(&defined) || found.iter().any(|(_, seen)| seen == folder) {
            continue;
        }
        found.push((file.clone(), folder.to_owned()));
    }
    found
}

/// Whether `directory` (relative to `root`) holds a later layout's definition on disk, so the working tree authors
/// projections although this CLI reads none of them.
pub fn present_on_disk(root: &Path, directory: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(root.join(directory)) else {
        return false;
    };
    entries.filter_map(Result::ok).any(|entry| {
        let folder = entry.path();
        folder.is_dir()
            && !folder.join(crate::layout::DEFINITION).exists()
            && std::fs::read_dir(&folder).is_ok_and(|files| {
                files.filter_map(Result::ok).any(|file| {
                    let name = file.file_name().to_string_lossy().into_owned();
                    name.starts_with(DEFINITION_STEM) && file.path().is_file()
                })
            })
    })
}

/// The folders in `directory` among `files` that hold files but no definition of any layout, sorted.
pub fn unrecognized_folders(directory: &str, files: &[String]) -> Vec<String> {
    let prefix = format!("{directory}/");
    let mut folders: Vec<String> = files
        .iter()
        .filter_map(|file| file.strip_prefix(&prefix)?.split_once('/').map(|(folder, _)| folder.to_owned()))
        .filter(|folder| !folder.is_empty())
        .collect();
    folders.dedup();
    folders.retain(|folder| {
        !files.iter().any(|file| {
            file.strip_prefix(&prefix)
                .and_then(|name| name.strip_prefix(&format!("{folder}/")))
                .is_some_and(|name| name.starts_with(DEFINITION_STEM) && !name.contains('/'))
        })
    });
    folders
}

/// Why the file at `path`, a later layout's definition, isn't read.
pub fn newer_layout(path: &str) -> String {
    format!(
        "{path} is a projection definition in a newer layout than this Projections CLI ({}) reads, which finds each projection's definition in <id>/{}: this repository uses a newer version of Projections. Upgrade the CLI: {}",
        crate::VERSION,
        crate::layout::DEFINITION,
        upgrade()
    )
}

/// Why an environment file at `path` with `value` can't be read, when its version is later than this CLI reads.
pub fn newer_environment(path: &str, value: &Value) -> Option<String> {
    let version = value["version"].as_u64().filter(|version| *version > ENVIRONMENT_VERSION)?;
    (value["format"] == "projections.environment").then(|| {
        format!(
            "{path} is an environment file of a newer version ({version}) than this Projections CLI ({}) reads (up to {ENVIRONMENT_VERSION}): this repository uses a newer version of Projections. Upgrade the CLI: {}",
            crate::VERSION,
            upgrade()
        )
    })
}

/// The warning for a definition directory holding projection folders (`folders`, the first few) but no definition this
/// CLI reads.
pub fn unrecognized_warning(directory: &str, folders: &[String]) -> String {
    let named: Vec<String> = folders.iter().map(|folder| format!("{directory}/{folder}/")).collect();
    format!(
        "projections: warning: {} holds no {} this CLI ({}) reads, so it finds no projections there. If this repository uses a newer version of Projections, upgrade the CLI: {}",
        named.join(", "),
        crate::layout::DEFINITION,
        crate::VERSION,
        upgrade()
    )
}

/// Whether this process has warned of unrecognized projection folders.
static WARNED: AtomicBool = AtomicBool::new(false);

/// Warns on standard error, once per process, of the first definition directory among `files` (a revision's,
/// repository-relative) whose folders in the working tree of the repository at `root` hold no definition. For a
/// revision that defines nothing.
pub fn warn_unrecognized(root: &Path, files: &[String]) {
    for directory in crate::project::directories() {
        let folders: Vec<String> = unrecognized_folders(&directory, files)
            .into_iter()
            .filter(|folder| root.join(&directory).join(folder).is_dir())
            .collect();
        if !folders.is_empty() && !WARNED.swap(true, Ordering::Relaxed) {
            eprintln!("{}", unrecognized_warning(&directory, &folders));
        }
    }
}

/// The later layout's definitions among a revision's `files` in each definition directory: `(path, folder, why it
/// isn't read)`.
pub fn layout_definitions(files: &[String]) -> Vec<(String, String, String)> {
    crate::project::directories()
        .iter()
        .flat_map(|directory| newer_layout_files(directory, files))
        .map(|(path, folder)| {
            let message = newer_layout(&path);
            (path, folder, message)
        })
        .collect()
}

/// Whether a later layout's definitions, as [`layout_definitions`] lists them, include projection `id`'s.
pub fn defines(newer: &[(String, String, String)], id: &str) -> bool {
    newer.iter().any(|(_, folder, _)| folder == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_later_definition_schema_is_newer_and_this_one_is_not() {
        let later = json!({"$schema": "https://schemas.projections.githubnext.com/definition/v1.json", "id": "map"});
        let message = newer_definition(".github/projections/map/projection.json", &later).unwrap();
        assert!(message.contains("newer format (definition v1)"), "{message}");
        assert!(message.contains("Upgrade the CLI:"), "{message}");
        let current = json!({"$schema": "https://schemas.projections.githubnext.com/definition/v0.json"});
        assert_eq!(newer_definition("p", &current), None);
        assert_eq!(
            newer_definition("p", &json!({"$schema": "https://example.com/definition/v9.json"})),
            None
        );
        assert_eq!(newer_definition("p", &json!({"id": "map"})), None);
    }

    #[test]
    fn a_projection_folder_s_other_definition_file_is_a_later_layout() {
        assert_eq!(newer_layout_folder("map/projection.yaml"), Some("map"));
        assert_eq!(newer_layout_folder("map/projection.v2.json"), Some("map"));
        assert_eq!(newer_layout_folder("map/projection.json"), None);
        assert_eq!(newer_layout_folder("map/rules.yaml"), None);
        assert_eq!(newer_layout_folder("map/renderer/projection.yaml"), None);
        assert_eq!(newer_layout_folder("projection.yaml"), None);
    }

    #[test]
    fn a_later_environment_version_is_newer() {
        let later = json!({"format": "projections.environment", "version": 1});
        assert!(newer_environment("e", &later).unwrap().contains("newer version (1)"));
        assert_eq!(
            newer_environment("e", &json!({"format": "projections.environment", "version": 0})),
            None
        );
        assert_eq!(newer_environment("e", &json!({"format": "other", "version": 3})), None);
    }

    #[test]
    fn upgrading_names_the_install_guide() {
        assert!(upgrade().contains("docs/agents/install.md"), "{}", upgrade());
    }

    #[test]
    fn folders_are_told_apart_by_the_definition_file_they_hold() {
        let files: Vec<String> = [
            "d/current/projection.json",
            "d/current/projection.yaml",
            "d/later/extract.mjs",
            "d/later/projection.yaml",
            "d/later/projection.yml",
            "d/unfinished/extract.mjs",
            "d/flat.json",
        ]
        .map(str::to_owned)
        .into();
        assert_eq!(
            newer_layout_files("d", &files),
            [("d/later/projection.yaml".to_owned(), "later".to_owned())]
        );
        assert_eq!(unrecognized_folders("d", &files), ["unfinished"]);
    }
}
