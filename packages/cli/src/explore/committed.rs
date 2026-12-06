//! The repository's files as its last commit has them, and the package versions its manifests declare there: what each
//! revision a sweep or comparison reads installs, rather than what the working tree has installed. A commit's own
//! workspace installs the Node packages its lockfile names (or a prepare step does), so a package installed or
//! upgraded only in the working tree is missing from every other revision.

use serde_json::Value;
use std::path::Path;

use crate::runtime::Runner;

/// Reads a file (project-relative): its text, if it has one.
type Read<'a> = Box<dyn Fn(&str) -> Option<String> + 'a>;

/// Reads a file (project-relative) as the last commit has it.
pub(crate) struct Committed<'a> {
    read: Read<'a>,
}

/// Said of a need every revision has though the working tree meets it, or one only committing (and a prepare step, for
/// revisions from before that) meets for every revision.
pub(super) const EVERY_REVISION: &str = "every revision a sweep or comparison reads installs its own Node packages from its lockfile (with --trust), so commit the change to package.json and the lockfile; revisions from before it need a prepare step in .github/projections/environment.json that installs it, which runs in each revision's workspace";

impl<'a> Committed<'a> {
    /// The last commit (`HEAD`) of the repository at `root`; nothing before the first commit.
    pub(crate) fn head(runner: &'a Runner, root: &'a Path) -> Self {
        Self {
            read: Box::new(move |path| {
                let path = match crate::project::prefix() {
                    "" => path.to_owned(),
                    prefix => format!("{prefix}/{path}"),
                };
                let bytes = runner.git(root, &["show", &format!("HEAD:{path}")], None, 16 * 1024 * 1024).ok()?;
                String::from_utf8(bytes).ok()
            }),
        }
    }

    /// The files of the project at `project` as they are on disk, as though everything were committed.
    #[cfg(test)]
    pub(crate) fn working_tree(project: &'a Path) -> Self {
        Self {
            read: Box::new(move |path| std::fs::read_to_string(project.join(path)).ok()),
        }
    }

    /// The text of `path` (project-relative), as the last commit has it.
    pub(super) fn text(&self, path: &str) -> Option<String> {
        (self.read)(path)
    }

    /// The version range of `package` the last commit has resolve from `directory` (project-relative), as Node resolves
    /// it: the nearest `package.json` from there up that names it among its dependencies, development, optional or
    /// otherwise, with a pnpm catalog's range (`catalog:`) read from `pnpm-workspace.yaml`; and that manifest's path.
    pub(super) fn declared(&self, directory: &str, package: &str) -> Option<Declared> {
        let mut current = directory.trim_matches('/').to_owned();
        loop {
            let manifest = if current.is_empty() {
                "package.json".to_owned()
            } else {
                format!("{current}/package.json")
            };
            let range = self
                .text(&manifest)
                .and_then(|text| serde_json::from_str::<Value>(projections_extractor_sdk::without_bom(&text)).ok())
                .and_then(|value| {
                    ["dependencies", "devDependencies", "optionalDependencies"]
                        .iter()
                        .find_map(|field| value[*field][package].as_str().map(str::to_owned))
                });
            if let Some(range) = range {
                let range = match range.strip_prefix("catalog:") {
                    Some(name) => self.catalog(name.trim(), package).unwrap_or(range),
                    None => range,
                };
                return Some(Declared { manifest, range });
            }
            if current.is_empty() {
                return None;
            }
            current = current.rsplit_once('/').map_or(String::new(), |(parent, _)| parent.to_owned());
        }
    }

    /// The range pnpm's `catalog` (or its named catalog `name`) in `pnpm-workspace.yaml` gives `package`.
    fn catalog(&self, name: &str, package: &str) -> Option<String> {
        catalog_range(&self.text("pnpm-workspace.yaml")?, name, package)
    }
}

/// A package's version range as a manifest declares it.
pub(super) struct Declared {
    /// The project-relative path of the `package.json` that declares it.
    pub(super) manifest: String,
    pub(super) range: String,
}

impl Declared {
    /// The package an npm alias (`npm:@typescript/native-preview@^7`) installs in its place, if it names one.
    pub(super) fn alias(&self) -> Option<&str> {
        let aliased = self.range.strip_prefix("npm:")?;
        // A scoped name's own `@` comes first.
        let at = aliased[1..].find('@').map_or(aliased.len(), |index| index + 1);
        Some(&aliased[..at])
    }

    /// The major and minor version of the lowest version the range allows (`^5.4.2`, `~6.0`, `>=5 <7`, `5.x`, an
    /// alias's range); none for one that names no version (`latest`, `*`, `workspace:*`, a path or a Git URL).
    pub(super) fn version(&self) -> Option<(u32, u32)> {
        let range = match self.range.strip_prefix("npm:") {
            Some(aliased) => aliased[1..].find('@').map_or("", |index| &aliased[index + 2..]),
            None => &self.range,
        };
        let range = range.trim_start_matches(['^', '~', '>', '=', 'v', ' ']);
        let mut parts = range.split(['.', '-', ' ', '|']);
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next().and_then(|part| part.parse().ok()).unwrap_or(0);
        Some((major, minor))
    }
}

/// The range a `pnpm-workspace.yaml`'s default catalog (`name` empty or `default`), or its named catalog, gives
/// `package`: `catalog:` and `catalogs:` read as YAML maps of package names to ranges, by indentation.
fn catalog_range(yaml: &str, name: &str, package: &str) -> Option<String> {
    let unquote = |text: &str| text.trim().trim_matches(['\'', '"']).to_owned();
    let targets: Vec<Vec<&str>> = if name.is_empty() || name == "default" {
        vec![vec!["catalog"], vec!["catalogs", "default"]]
    } else {
        vec![vec!["catalogs", name]]
    };
    // The keys of the maps the line is in, with their indentation.
    let mut parents: Vec<(usize, String)> = Vec::new();
    for line in yaml.lines() {
        let line = line.split(" #").next().unwrap_or(line).trim_end();
        let content = line.trim_start();
        if content.is_empty() || content.starts_with('#') || content.starts_with('-') {
            continue;
        }
        let Some((key, value)) = content.split_once(':') else { continue };
        let indent = line.len() - content.len();
        while parents.last().is_some_and(|(column, _)| *column >= indent) {
            parents.pop();
        }
        let (key, value) = (unquote(key), unquote(value));
        if value.is_empty() {
            parents.push((indent, key));
        } else if key == package
            && targets
                .iter()
                .any(|target| parents.iter().map(|(_, key)| key.as_str()).eq(target.iter().copied()))
        {
            return Some(value);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_declared_range_is_the_nearest_manifest_that_names_the_package_with_its_catalog_resolved() {
        let project = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = project.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write(
            "package.json",
            r#"{"devDependencies": {"typescript": "catalog:", "@typescript/typescript6": "catalog:legacy"}}"#,
        );
        write("packages/app/package.json", r#"{"dependencies": {"@nestjs/core": "^10.4.1"}}"#);
        write(
            "pnpm-workspace.yaml",
            "packages:\n  - packages/*\ncatalog:\n  'typescript': ^7.0.0-dev.1 # native\n  vite: ^6\ncatalogs:\n  legacy:\n    \"@typescript/typescript6\": ~6.0.2\n",
        );
        let committed = Committed::working_tree(project.path());
        let typescript = committed.declared("packages/app", "typescript").unwrap();
        assert_eq!(
            (typescript.manifest.as_str(), typescript.range.as_str()),
            ("package.json", "^7.0.0-dev.1")
        );
        assert_eq!(typescript.version(), Some((7, 0)));
        assert_eq!(
            committed.declared("packages/app", "@typescript/typescript6").unwrap().range,
            "~6.0.2"
        );
        let nest = committed.declared("packages/app", "@nestjs/core").unwrap();
        assert_eq!(
            (nest.manifest.as_str(), nest.version()),
            ("packages/app/package.json", Some((10, 4)))
        );
        assert!(committed.declared("packages/app", "react").is_none());

        let declared = |range: &str| Declared {
            manifest: "package.json".to_owned(),
            range: range.to_owned(),
        };
        assert_eq!(
            declared("npm:@typescript/native-preview@^7.0.0").alias(),
            Some("@typescript/native-preview")
        );
        assert_eq!(declared("npm:@typescript/native-preview@^7.0.0").version(), Some((7, 0)));
        assert_eq!(declared(">=5.4 <7").version(), Some((5, 4)));
        assert_eq!(declared("5.x").version(), Some((5, 0)));
        assert_eq!(declared("workspace:*").version(), None);
        assert_eq!(declared("latest").version(), None);
        assert_eq!(declared("^5.9.3").alias(), None);
    }
}
