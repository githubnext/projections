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

/// `said`, what a restore reported, with the project's and the repository's
/// directories (and the checkout's, when dependencies are borrowed from another)
/// made relative to the project (`src/App/App.csproj`, `../shared/Common.props`),
/// as the extraction's paths are: MSBuild and NuGet name the files of the
/// checkout by their absolute paths, which an extraction mustn't hold.
pub(crate) fn unrooted(cx: &Context, said: &str) -> String {
    let Some(project) = cx.directory() else {
        return said.to_owned();
    };
    let mut said = without_root(said, &project.to_string_lossy(), "", cfg!(windows));
    if let Some(checkout) = cx.checkout().ok().filter(|checkout| checkout != project) {
        said = without_root(&said, &checkout.to_string_lossy(), "", cfg!(windows));
    }
    if let Some(repository) = cx.repository_root().filter(|repository| *repository != project) {
        let depth = cx.project().split('/').filter(|part| !part.is_empty()).count();
        said = without_root(&said, &repository.to_string_lossy(), &"../".repeat(depth), cfg!(windows));
    }
    said
}

/// `text` with each occurrence of the directory `root` replaced by `prefix`, a
/// relative directory ending in `/` or empty for `.`: `root/src/App.cs` becomes
/// `{prefix}src/App.cs`, and `root` alone `.` or `prefix` without its `/`. On
/// Windows a path may be spelt with either separator and in any case. A sibling
/// whose name only begins with the root's last name (`/w/repo2` beside
/// `/w/repo`) isn't the root.
pub(crate) fn without_root(text: &str, root: &str, prefix: &str, windows: bool) -> String {
    let separator = |character: char| character == '/' || (windows && character == '\\');
    let same = |a: char, b: char| {
        if windows {
            (separator(a) && separator(b)) || a.to_lowercase().eq(b.to_lowercase())
        } else {
            a == b
        }
    };
    let continues_name = |character: char| character.is_alphanumeric() || matches!(character, '-' | '_' | '~');
    let root: Vec<char> = root.trim_end_matches(separator).chars().collect();
    if root.is_empty() {
        return text.to_owned();
    }
    let characters: Vec<char> = text.chars().collect();
    let mut result = String::with_capacity(text.len());
    let mut index = 0;
    while index < characters.len() {
        let end = index + root.len();
        let matched = characters
            .get(index..end)
            .is_some_and(|candidate| candidate.iter().zip(&root).all(|(a, b)| same(*a, *b)));
        let ends = match characters.get(end) {
            Some('.') => !characters.get(end + 1).copied().is_some_and(continues_name),
            Some(next) => !continues_name(*next),
            None => true,
        };
        if !(matched && ends) {
            result.push(characters[index]);
            index += 1;
            continue;
        }
        if characters.get(end).copied().is_some_and(separator) {
            result.push_str(prefix);
            index = end + 1;
        } else {
            result.push_str(prefix.strip_suffix('/').unwrap_or("."));
            index = end;
        }
    }
    result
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

#[cfg(test)]
mod tests {
    use super::without_root;

    #[test]
    fn a_root_is_made_relative_however_windows_spells_it() {
        let root = r"C:\src\My Repo";
        for (said, expected) in [
            (
                r"error at C:\src\My Repo\src\App\App.csproj: no",
                r"error at src\App\App.csproj: no",
            ),
            (r"error at c:/SRC/my repo/src/App.csproj: no", "error at src/App.csproj: no"),
            (r"restoring C:\src\My Repo: failed", "restoring .: failed"),
            (r"beside C:\src\My Repo2\App.csproj", r"beside C:\src\My Repo2\App.csproj"),
        ] {
            assert_eq!(without_root(said, root, "", true), expected, "{said}");
        }
        assert_eq!(
            without_root(r"'C:\src\My Repo\shared\Common.props'", r"C:\src\My Repo\", "../../", true),
            r"'../../shared\Common.props'"
        );
    }

    #[test]
    fn elsewhere_a_root_is_compared_as_written() {
        assert_eq!(without_root("in /w/repo/src/App.csproj", "/w/repo", "", false), "in src/App.csproj");
        assert_eq!(without_root("cd /w/repo: exit 1", "/w/repo", "../", false), "cd ..: exit 1");
        for unchanged in ["/W/REPO/src/App.csproj", "/w/repo-old/App.csproj", "/w/repo.git/HEAD"] {
            assert_eq!(without_root(unchanged, "/w/repo", "", false), unchanged);
        }
    }
}
