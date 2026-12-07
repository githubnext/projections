//! What a `go.mod` says about the modules beside it: the module path it declares, the modules the root one requires
//! or replaces, and whether a module has release tags of its own.

use std::sync::LazyLock;

/// A semantic version tag: `v1.2.3`, with any prerelease and build metadata.
static VERSION: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(
        r"^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?(\+[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?$",
    )
    .expect("a valid expression")
});

/// A major version suffix of a module path: `/v2`.
static MAJOR: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(^|/)v([2-9]|[1-9][0-9]+)$").expect("a valid expression"));

/// The module path a `go.mod` declares.
pub(super) fn module_path(text: &str) -> Option<String> {
    text.lines()
        .map(|line| line.split("//").next().unwrap_or_default().trim())
        .find_map(|line| line.strip_prefix("module"))
        .filter(|rest| rest.starts_with([' ', '\t']))
        .and_then(|rest| fields(rest).into_iter().next())
        .filter(|path| !path.is_empty())
}

/// The arguments of a directive, each unquoted: Go accepts `"interpreted"` and `` `raw` `` strings, which may hold
/// spaces.
fn fields(text: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        let field = match character {
            ' ' | '\t' => continue,
            '"' => {
                let mut field = String::new();
                while let Some(character) = characters.next().filter(|character| *character != '"') {
                    field.extend(if character == '\\' { characters.next() } else { Some(character) });
                }
                field
            }
            '`' => characters.by_ref().take_while(|character| *character != '`').collect(),
            first => std::iter::once(first)
                .chain(characters.by_ref().take_while(|character| !matches!(character, ' ' | '\t')))
                .collect(),
        };
        fields.push(field);
    }
    fields
}

/// What the root `go.mod` requires and replaces.
#[derive(Debug, Default)]
pub(super) struct Requirements {
    /// Module paths it requires, and those its replacements replace.
    paths: Vec<String>,
    /// Local directories its replacements point to (`=> ./api`), relative to the root.
    directories: Vec<String>,
}

impl Requirements {
    pub(super) fn read(text: &str) -> Self {
        let mut requirements = Self::default();
        let mut block: Option<&str> = None;
        for line in text.lines() {
            let line = line.split("//").next().unwrap_or_default().trim();
            let (directive, entry) = if let Some(directive) = block {
                if line == ")" {
                    block = None;
                    continue;
                }
                (directive, line)
            } else {
                let Some((directive, rest)) = line.split_once([' ', '\t']) else {
                    continue;
                };
                if rest.trim() == "(" {
                    block = Some(directive);
                    continue;
                }
                (directive, rest.trim())
            };
            match (directive, entry.split_once("=>")) {
                ("require", _) => requirements.paths.extend(fields(entry).into_iter().next()),
                ("replace", Some((old, new))) => {
                    requirements.paths.extend(fields(old).into_iter().next());
                    let new = fields(new).into_iter().next().unwrap_or_default();
                    // A local directory, not a module path.
                    if new.starts_with('.') {
                        requirements.directories.extend(within(&new));
                    }
                }
                _ => {}
            }
        }
        requirements
    }

    /// Whether the module at `directory` with module path `path` is required or replaced.
    pub(super) fn includes(&self, path: Option<&str>, directory: &str) -> bool {
        path.is_some_and(|path| self.paths.iter().any(|required| required == path))
            || self.directories.iter().any(|replacement| replacement == directory)
    }
}

/// The directory a local replacement `path` names, relative to the root module's and resolved lexically
/// (`./services/../sdk` is `sdk`); `None` for one outside it.
fn within(path: &str) -> Option<String> {
    let mut segments = Vec::new();
    for segment in path.split(['/', '\\']) {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop()?;
            }
            segment => segments.push(segment),
        }
    }
    Some(segments.join("/")).filter(|directory| !directory.is_empty())
}

/// Whether `tags` hold a release of the module at the repository-relative `directory` with module path `path`:
/// `<directory>/vX.Y.Z`. A major version's module in its own directory (`sdk/v2`, declaring `…/sdk/v2`) is tagged as
/// the directory above it is, with that major version (`sdk/v2.0.0`).
pub(super) fn tagged(tags: &[String], directory: &str, path: Option<&str>) -> bool {
    let major = MAJOR
        .find(directory)
        .filter(|found| path.is_some_and(|path| path.ends_with(&format!("/{}", found.as_str().trim_start_matches('/')))));
    let prefix = match major {
        Some(found) if found.start() == 0 => String::new(),
        Some(found) => format!("{}/", &directory[..found.start()]),
        None => format!("{directory}/"),
    };
    let wanted = major.map(|found| found.as_str().trim_start_matches(['/', 'v']));
    tags.iter()
        .filter_map(|tag| tag.strip_prefix(&prefix))
        .filter_map(|version| VERSION.captures(version))
        .any(|version| wanted.is_none_or(|wanted| &version[1] == wanted))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(tags: &[&str]) -> Vec<String> {
        tags.iter().map(|tag| (*tag).to_owned()).collect()
    }

    #[test]
    fn requirements_and_replacements_name_modules() {
        let required = Requirements::read(
            "module example.com/server\n\nrequire example.com/one v1.0.0\nrequire (\n\t\"example.com/two\" v1.2.0 // indirect\n)\n\
             replace (\n\texample.com/three => ./three\n\texample.com/four v1.0.0 => \"./public sdk\"\n\texample.com/five => example.com/fork v1.0.0\n)\n",
        );
        for path in [
            "example.com/one",
            "example.com/two",
            "example.com/three",
            "example.com/four",
            "example.com/five",
        ] {
            assert!(required.includes(Some(path), "elsewhere"), "{path}");
        }
        // A quoted local replacement keeps its spaces; a module replaced by another module names no directory.
        assert!(required.includes(Some("example.com/renamed"), "public sdk"));
        assert!(required.includes(None, "three"));
        let local = Requirements::read("replace example.com/a => ./services/../sdk\nreplace example.com/b => ../sibling\n");
        assert!(local.includes(None, "sdk"));
        assert_eq!(local.directories, ["sdk"]);
        assert!(!required.includes(Some("example.com/fork"), "fork"));
        assert_eq!(
            module_path("// The SDK.\nmodule `example.com/sdk` // comment\n").as_deref(),
            Some("example.com/sdk")
        );
        assert_eq!(module_path("modules x\n"), None);
    }

    #[test]
    fn a_release_tag_is_a_whole_semantic_version() {
        let released = tags(&["sdk/v1.2.3", "api/v0.3.1-rc.1+build.5"]);
        assert!(tagged(&released, "sdk", Some("example.com/sdk")));
        assert!(tagged(&released, "api", None));
        for unreleased in [
            "tools/v1.2.3_backup",
            "tools/v1.2",
            "tools/v01.2.3",
            "tools/vnext",
            "tool/v1.0.0",
            "v1.0.0",
        ] {
            assert!(!tagged(&tags(&[unreleased]), "tools", Some("example.com/tools")), "{unreleased}");
        }
    }

    #[test]
    fn a_major_version_directory_is_tagged_as_the_directory_above_it() {
        let released = tags(&["sdk/v2.0.0"]);
        assert!(tagged(&released, "sdk/v2", Some("example.com/repo/sdk/v2")));
        // Another major version's releases aren't this module's.
        assert!(!tagged(
            &tags(&["sdk/v1.2.3", "sdk/v3.0.0", "sdk/v20.0.0"]),
            "sdk/v2",
            Some("example.com/repo/sdk/v2")
        ));
        assert!(!tagged(&tags(&["sdk/v2/v2.0.0"]), "sdk/v2", Some("example.com/repo/sdk/v2")));
        // Only when the module path ends in that major version: a `v2` directory of another module is its own.
        assert!(!tagged(&released, "sdk/v2", Some("example.com/repo/sdk")));
        assert!(tagged(&tags(&["sdk/v2/v0.1.0"]), "sdk/v2", Some("example.com/repo/sdk")));
        assert!(tagged(&tags(&["v3.1.0"]), "v3", Some("example.com/repo/v3")));
    }
}
