//! The repository's files as its last commit has them, and the versions of a package each revision installs: what its
//! manifests declare there, and when a range allows versions both sides of a bound, what its lockfile resolves. A
//! commit's own workspace installs the Node packages its lockfile names (or a prepare step does), so a package
//! installed or upgraded only in the working tree is missing from every other revision.

use serde_json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;
use std::rc::Rc;

use crate::runtime::Runner;

mod lockfile;
mod range;

use lockfile::Resolution;

pub(super) use range::{Fit, Version};

/// Reads a file: its text, if it has one.
type Read<'a> = Box<dyn Fn(&str) -> Option<String> + 'a>;

/// Reads files as the last commit has them, each once.
pub(crate) struct Committed<'a> {
    /// Reads a file by its repository-relative path.
    read: Read<'a>,
    /// The project's directory in the repository (`crate::project::prefix`), `""` at its root.
    prefix: String,
    /// Every path read so far, found or not.
    read_already: RefCell<BTreeMap<String, Option<Rc<str>>>>,
}

/// Said of a need every revision has though the working tree meets it, or one only committing (and a prepare step, for
/// revisions from before that) meets for every revision.
pub(super) const EVERY_REVISION: &str = "every revision a sweep or comparison reads installs its own Node packages from its lockfile (with --trust), so commit the change to package.json and the lockfile; revisions from before it need a prepare step in .github/projections/environment.json that installs it, which runs in each revision's workspace";

/// Each directory from `directory` (project-relative) up to the project's root, which is `""`.
fn ancestors(directory: &str) -> Vec<String> {
    let mut current = directory.trim_matches('/').to_owned();
    let mut found = vec![current.clone()];
    while !current.is_empty() {
        current = current.rsplit_once('/').map_or(String::new(), |(parent, _)| parent.to_owned());
        found.push(current.clone());
    }
    found
}

/// `name` in `directory` (project-relative).
fn join(directory: &str, name: &str) -> String {
    if directory.is_empty() {
        name.to_owned()
    } else {
        format!("{directory}/{name}")
    }
}

impl<'a> Committed<'a> {
    fn new(read: Read<'a>, prefix: &str) -> Self {
        Self {
            read,
            prefix: prefix.to_owned(),
            read_already: RefCell::default(),
        }
    }

    /// The last commit (`HEAD`) of the repository at `root`; nothing before the first commit.
    pub(crate) fn head(runner: &'a Runner, root: &'a Path) -> Self {
        Self::new(
            Box::new(move |path| {
                let bytes = runner.git(root, &["show", &format!("HEAD:{path}")], None, 64 * 1024 * 1024).ok()?;
                String::from_utf8(bytes).ok()
            }),
            crate::project::prefix(),
        )
    }

    /// The files of the project at `project` as they are on disk, as though everything were committed.
    #[cfg(test)]
    pub(crate) fn working_tree(project: &'a Path) -> Self {
        Self::new(Box::new(move |path| std::fs::read_to_string(project.join(path)).ok()), "")
    }

    /// The text of `path` (project-relative), as the last commit has it.
    pub(super) fn text(&self, path: &str) -> Option<Rc<str>> {
        self.repository_text(&join(&self.prefix, path))
    }

    /// The text of `path` (repository-relative), as the last commit has it.
    fn repository_text(&self, path: &str) -> Option<Rc<str>> {
        if let Some(found) = self.read_already.borrow().get(path) {
            return found.clone();
        }
        let found: Option<Rc<str>> = (self.read)(path).map(Into::into);
        self.read_already.borrow_mut().insert(path.to_owned(), found.clone());
        found
    }

    /// The nearest directory from `directory` (project-relative) up to the project's that holds one of `names`, and
    /// which: the first of them there.
    fn nearest(&self, directory: &str, names: &[&str]) -> Option<(String, String)> {
        ancestors(directory).into_iter().find_map(|ancestor| {
            names
                .iter()
                .find(|name| self.text(&join(&ancestor, name)).is_some())
                .map(|name| (ancestor.clone(), (*name).to_owned()))
        })
    }

    /// The version range of `package` the last commit has resolve from `directory` (project-relative), as Node resolves
    /// it: the nearest `package.json` from there up that names it among its dependencies, development, optional or
    /// otherwise, with a pnpm catalog's range (`catalog:`, `catalog:<name>`) read from the nearest
    /// `pnpm-workspace.yaml` above it.
    pub(super) fn declared(&self, directory: &str, package: &str) -> Option<Declared> {
        ancestors(directory).into_iter().find_map(|ancestor| {
            let manifest = join(&ancestor, "package.json");
            let text = self.text(&manifest)?;
            let value: Value = serde_json::from_str(projections_extractor_sdk::without_bom(&text)).ok()?;
            let range = ["dependencies", "devDependencies", "optionalDependencies"]
                .iter()
                .find_map(|field| value[*field][package].as_str())?;
            let range = match range.strip_prefix("catalog:") {
                Some(name) => self.catalog(&ancestor, name.trim(), package).unwrap_or_else(|| range.to_owned()),
                None => range.to_owned(),
            };
            Some(Declared { manifest, range })
        })
    }

    /// The range pnpm's default catalog, or its catalog `name`, in the nearest `pnpm-workspace.yaml` from `directory`
    /// up, gives `package`.
    fn catalog(&self, directory: &str, name: &str, package: &str) -> Option<String> {
        let (root, file) = self.nearest(directory, &["pnpm-workspace.yaml"])?;
        let workspace = projections_rules_yaml::parse(&self.text(&join(&root, &file))?).ok()?.value;
        let range = if name.is_empty() || name == "default" {
            workspace["catalog"]
                .get(package)
                .or_else(|| workspace["catalogs"]["default"].get(package))
        } else {
            workspace["catalogs"][name].get(package)
        }?;
        match range {
            Value::String(range) => Some(range.clone()),
            Value::Number(number) => Some(number.to_string()),
            _ => None,
        }
    }

    /// What each revision installs for `package` where the extractor resolves it from `directory`: what the pnpm or npm
    /// lockfile that governs it locks (or that it locks none), else the range the nearest manifest declares. None when
    /// neither says.
    pub(super) fn install(&self, directory: &str, package: &str) -> Option<Install> {
        match lockfile::resolved(self, directory, package) {
            Some(Resolution::Locked {
                lockfile,
                alias,
                written,
                version,
            }) => Some(Install {
                package: alias.unwrap_or_else(|| package.to_owned()),
                versions: version.map_or(Versions::Unknown, Versions::Locked),
                source: lockfile,
                written,
            }),
            Some(Resolution::Missing { lockfile }) => Some(Install {
                package: package.to_owned(),
                versions: Versions::Missing,
                source: lockfile,
                written: String::new(),
            }),
            None => {
                let declared = self.declared(directory, package)?;
                Some(Install {
                    package: declared.alias().unwrap_or(package).to_owned(),
                    versions: range::parse(declared.version_range()).map_or(Versions::Unknown, Versions::Range),
                    source: declared.manifest.clone(),
                    written: declared.range.clone(),
                })
            }
        }
    }
}

/// A package's version range as a manifest declares it.
pub(super) struct Declared {
    /// The project-relative path of that `package.json`.
    pub(super) manifest: String,
    pub(super) range: String,
}

impl Declared {
    /// The package an npm alias (`npm:@typescript/native-preview@^7`) installs in its place, if it names one.
    pub(super) fn alias(&self) -> Option<&str> {
        let aliased = self.range.strip_prefix("npm:")?;
        // A scoped name's own `@` comes first.
        let at = aliased.get(1..)?.find('@').map_or(aliased.len(), |index| index + 1);
        Some(&aliased[..at])
    }

    /// The range of versions it allows: an alias's own range, after its package's name.
    fn version_range(&self) -> &str {
        match self.range.strip_prefix("npm:") {
            Some(aliased) => aliased
                .get(1..)
                .and_then(|rest| rest.find('@'))
                .map_or("", |index| &aliased[index + 2..]),
            None => &self.range,
        }
    }
}

/// What each revision installs for a dependency.
pub(super) struct Install {
    /// The package installed: an alias's, else the dependency itself.
    pub(super) package: String,
    versions: Versions,
    /// Where that is said: the lockfile, or the manifest that declares its range.
    pub(super) source: String,
    /// The version or range it says, as written there.
    pub(super) written: String,
}

/// The versions a dependency installs.
enum Versions {
    /// The version its lockfile locks.
    Locked(range::Point),
    /// The versions its declared range allows.
    Range(Vec<(range::Point, range::Point)>),
    /// Something, but not which version (a link, a path, a tag).
    Unknown,
    /// Nothing: the lockfile that governs it has no entry for it.
    Missing,
}

impl Install {
    /// Whether anything is installed for it.
    pub(super) fn installed(&self) -> bool {
        !matches!(self.versions, Versions::Missing)
    }

    /// How the versions it may install compare with those from `low` up to before `high`: none when that can't be told.
    pub(super) fn fit(&self, low: Version, high: Version) -> Option<Fit> {
        match &self.versions {
            Versions::Locked(version) => range::fit(&[range::at(*version)], low, high),
            Versions::Range(allowed) => range::fit(allowed, low, high),
            Versions::Unknown | Versions::Missing => None,
        }
    }
}

#[cfg(test)]
mod tests;
