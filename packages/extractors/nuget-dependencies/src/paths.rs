//! Projects identified by their paths: several can share a restore project name
//! (the same `AssemblyName` or file name in different directories).

use anyhow::Result;
use projections_extractor_sdk::Context;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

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

/// `said`, what a restore reported, with the directories of the project, the
/// repository and, when dependencies are borrowed from another checkout, that
/// checkout's, made relative to the project (`src/App/App.csproj`,
/// `../shared/Common.props`), as the extraction's paths are: MSBuild and NuGet
/// name the files of the checkout by their absolute paths, which an extraction
/// mustn't hold. Each is found in every spelling the runner refuses
/// ([`spellings`]).
pub(crate) fn unrooted(cx: &Context, said: &str) -> String {
    let Some(project) = cx.directory() else {
        return said.to_owned();
    };
    let depth = cx.project().split('/').filter(|part| !part.is_empty()).count();
    let up = "../".repeat(depth);
    let checkout = cx.checkout().ok();
    // The project's directories before the roots that hold them.
    let mut directories: Vec<(PathBuf, &str)> = vec![(project.to_owned(), "")];
    directories.extend(checkout.clone().map(|checkout| (checkout, "")));
    directories.extend(cx.repository_root().map(|repository| (repository.to_owned(), up.as_str())));
    directories.extend(
        checkout
            .and_then(|checkout| checkout.ancestors().nth(depth).map(Path::to_owned))
            .map(|root| (root, up.as_str())),
    );
    let windows = cfg!(windows);
    let mut said = said.to_owned();
    for (directory, prefix) in directories {
        for spelling in spellings(&directory.to_string_lossy(), windows) {
            said = without_root(&said, &spelling, prefix, windows);
        }
    }
    said
}

/// How a message may spell the directory `root`, longest first: on Windows in
/// its verbatim form (`\\?\C:\…`, `\\?\UNC\server\…`), percent-encoded as a
/// `file:` URL spells it (`C:/src/my%20repo`), and as it is.
pub(crate) fn spellings(root: &str, windows: bool) -> Vec<String> {
    let mut spellings = vec![];
    if windows {
        match root.strip_prefix(r"\\") {
            Some(share) if !share.starts_with('?') => spellings.push(format!(r"\\?\UNC\{share}")),
            Some(_) => {}
            None => spellings.push(format!(r"\\?\{root}")),
        }
    }
    let encoded = percent_encoded(root);
    if encoded != root {
        spellings.push(encoded);
    }
    spellings.push(root.to_owned());
    spellings
}

/// `path` as a URL spells it: each byte but a letter, a digit, `-`, `.`, `_`,
/// `~`, `:` or a separator as `%XX`.
fn percent_encoded(path: &str) -> String {
    path.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-._~:/\\".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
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
    use super::{spellings, without_root};

    /// `said` with every spelling of `root` made `prefix`, as [`super::unrooted`] does.
    fn unrooted(said: &str, root: &str, prefix: &str, windows: bool) -> String {
        spellings(root, windows)
            .iter()
            .fold(said.to_owned(), |said, spelling| without_root(&said, spelling, prefix, windows))
    }

    #[test]
    fn a_root_is_found_percent_encoded_and_in_its_verbatim_forms() {
        let drive = r"C:\src\my repo";
        for (said, expected) in [
            ("feed file:///C:/src/my%20repo/feed failed", "feed file:///feed failed"),
            (r"at \\?\C:\src\my repo\src\App.csproj", r"at src\App.csproj"),
            (r"at \\?\c:\SRC\my repo", "at ."),
        ] {
            assert_eq!(unrooted(said, drive, "", true), expected, "{said}");
        }
        let share = r"\\server\share\repo";
        for (said, expected) in [
            (r"at \\?\UNC\server\share\repo\App.csproj", "at App.csproj"),
            (r"at \\server\share\repo\App.csproj", "at App.csproj"),
            ("at file://server/share/repo/App.csproj", "at file:App.csproj"),
        ] {
            assert_eq!(unrooted(said, share, "", true), expected, "{said}");
        }
        assert_eq!(
            unrooted(
                "file:///tmp/my%20repo/feed and /tmp/my repo/App.csproj",
                "/tmp/my repo",
                "../",
                false
            ),
            "file://../feed and ../App.csproj"
        );
    }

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
