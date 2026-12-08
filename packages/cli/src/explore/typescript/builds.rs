//! The build needs of one application's package, for a proposal that reads one rather than every package of the
//! repository as `typescript-public-api` does: a NestJS application's, by the build need rule
//! ([`super::imports::needed`]) both share.

use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

use super::reader::Reader;
use super::tsconfig;

/// The build needs of the one package in `directory` of the project at `project`, read with `tsconfig`, for what it
/// `imports`: each reader with the specifiers it follows (a NestJS application's, by module system). The repository's
/// packages are found from the manifests among `files`, and `tracked` lists every committed file.
pub(in crate::explore) fn unbuilt_package(
    project: &Path,
    files: &[String],
    tracked: &[String],
    directory: &str,
    tsconfig: Option<&str>,
    imports: &[(Reader, Vec<String>)],
) -> Vec<Value> {
    let path = tsconfig::join(directory, "package.json").unwrap_or_else(|| "package.json".to_owned());
    let Some(manifest) = super::json_text(&project.join(&path)).and_then(|text| serde_json::from_str::<Value>(&text).ok()) else {
        return Vec::new();
    };
    let manifests: Vec<&String> = files
        .iter()
        .filter(|file| file.rsplit('/').next() == Some("package.json"))
        .collect();
    let workspace = super::imports::workspace_packages(project, &manifests);
    let listed: BTreeSet<&str> = tracked.iter().map(String::as_str).collect();
    let config = tsconfig
        .and_then(|path| tsconfig::Tsconfig::read(project, path))
        .unwrap_or_default();
    let mut needs: Vec<super::imports::Need> = Vec::new();
    for (reader, imported) in imports {
        for need in super::imports::needed(project, &listed, &workspace, &manifest, &config, imported, *reader) {
            if !needs.iter().any(|known| known.name() == need.name()) {
                needs.push(need);
            }
        }
    }
    super::imports::unbuilt(needs, tsconfig)
}
