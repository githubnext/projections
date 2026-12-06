//! Projects identified by their paths: several can share a restore project name
//! (the same `AssemblyName` or file name in different directories).

use anyhow::Result;
use projections_extractor_sdk::Context;
use std::collections::{BTreeMap, BTreeSet};

/// `relative`, a path in the project examined that `..` may leave (but not the repository), however it is spelled
/// (`./src/App/App.csproj`, `src//App/App.csproj`): as one spelling, relative to the project.
pub(crate) fn normalized(cx: &Context, relative: &str) -> Result<String> {
    let repository = cx.repository_path(relative)?;
    let project: Vec<&str> = cx.project().split('/').filter(|part| !part.is_empty()).collect();
    let parts: Vec<&str> = repository.split('/').filter(|part| !part.is_empty()).collect();
    let common = project.iter().zip(&parts).take_while(|(a, b)| a == b).count();
    let mut result = vec![".."; project.len() - common];
    result.extend(&parts[common..]);
    Ok(result.join("/"))
}

/// The longest end of the absolute `recorded` project path, from any machine and
/// either separator, that is one of `files`.
pub(crate) fn located(recorded: &str, files: &BTreeSet<&str>) -> Option<String> {
    let parts: Vec<&str> = recorded.split(['/', '\\']).filter(|part| !part.is_empty()).collect();
    (0..parts.len())
        .map(|start| parts[start..].join("/"))
        .find(|candidate| files.contains(candidate.as_str()))
}

/// Each project's label: its name, or where several share it (NuGet names are
/// case-insensitive), its name and the fewest trailing directories of its path that
/// tell them apart, or its whole path when its directory alone can't.
pub(crate) fn labels(names: &[&str], paths: &[&str]) -> Vec<String> {
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (index, name) in names.iter().enumerate() {
        groups.entry(name.to_lowercase()).or_default().push(index);
    }
    let mut labels: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
    for group in groups.values().filter(|group| group.len() > 1) {
        let directories: Vec<Vec<&str>> = group
            .iter()
            .map(|&index| {
                let mut parts: Vec<&str> = paths[index].split('/').collect();
                parts.pop();
                parts
            })
            .collect();
        let deepest = directories.iter().map(Vec::len).max().unwrap_or(0);
        let distinct = (1..=deepest).find_map(|depth| {
            let ends: Vec<String> = directories
                .iter()
                .map(|parts| parts[parts.len().saturating_sub(depth)..].join("/"))
                .collect();
            let unique: BTreeSet<&String> = ends.iter().collect();
            (unique.len() == ends.len() && ends.iter().all(|end| !end.is_empty())).then_some(ends)
        });
        for (position, &index) in group.iter().enumerate() {
            let place = distinct.as_ref().map_or(paths[index], |ends| ends[position].as_str());
            labels[index] = format!("{} ({place})", names[index]);
        }
    }
    labels
}

/// The project file `relative` (`../Lib/Lib.csproj`, either separator) names from
/// the directory of the project at `path`, or `None` outside the project examined.
pub(crate) fn joined(path: &str, relative: &str) -> Option<String> {
    let mut parts: Vec<&str> = path.split('/').collect();
    parts.pop();
    for part in relative.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}
