//! The modules of a located package: every `.py` and `.pyi` file under its directory that Python can import, named
//! by its dotted path, a module's stub read in its place when both exist (as type checkers read them).

use crate::constants::{PACKAGE_INIT, SOURCE_EXTENSION, STUB_EXTENSION};
use crate::layout::{Package, is_identifier};
use std::collections::BTreeMap;

/// One module the helper parses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleFile {
    /// Its dotted import name: `acme.client.session`.
    pub name: String,
    /// Its file, relative to the project.
    pub path: String,
    /// Whether it is a package's `__init__`, whose relative imports start from the package itself.
    pub package: bool,
}

/// The modules of `package` among `files` (sorted, relative to the project), sorted by name. A file whose path isn't
/// a dotted Python identifier (a `my-scripts/` directory, `setup-helpers.py`) can't be imported, so it isn't one.
pub fn modules(package: &Package, files: &[String]) -> Vec<ModuleFile> {
    let mut found: BTreeMap<String, (String, bool, bool)> = BTreeMap::new();
    let mut add = |name: String, path: &str, is_package: bool| {
        let stub = path.ends_with(&format!(".{STUB_EXTENSION}"));
        match found.get(&name) {
            // A stub stands in for its module; a module never replaces a stub.
            Some((_, _, true)) if !stub => {}
            _ => {
                found.insert(name, (path.to_owned(), is_package, stub));
            }
        }
    };
    if package.module {
        for extension in [SOURCE_EXTENSION, STUB_EXTENSION] {
            let path = format!("{}.{extension}", package.path);
            if files.binary_search(&path).is_ok() {
                add(package.name.clone(), &path, false);
            }
        }
    } else {
        let prefix = format!("{}/", package.path);
        let start = files.partition_point(|file| file.as_str() < prefix.as_str());
        for file in files[start..].iter().take_while(|file| file.starts_with(&prefix)) {
            let relative = &file[prefix.len()..];
            let Some((stem, extension)) = relative.rsplit_once('.') else {
                continue;
            };
            if extension != SOURCE_EXTENSION && extension != STUB_EXTENSION {
                continue;
            }
            let parts: Vec<&str> = stem.split('/').collect();
            if !parts.iter().all(|part| is_identifier(part)) {
                continue;
            }
            let is_package = parts.last() == Some(&PACKAGE_INIT);
            let parts = if is_package { &parts[..parts.len() - 1] } else { &parts[..] };
            let name = std::iter::once(package.name.as_str())
                .chain(parts.iter().copied())
                .collect::<Vec<_>>()
                .join(".");
            add(name, file, is_package);
        }
    }
    found
        .into_iter()
        .filter(|(name, (_, is_package, _))| !excluded(package, name, *is_package))
        .map(|(name, (path, package, _))| ModuleFile { name, path, package })
        .collect()
}

/// Whether the module `name` (a package's `__init__` when `is_package`) is in a subpackage `package` doesn't ship.
fn excluded(package: &Package, name: &str, is_package: bool) -> bool {
    let holder = if is_package {
        name
    } else {
        name.rsplit_once('.').map_or(name, |(parent, _)| parent)
    };
    package
        .excluded
        .iter()
        .any(|excluded| holder == excluded || holder.starts_with(&format!("{excluded}.")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modules_are_named_by_their_dotted_paths_and_stubs_stand_in_for_sources_and_excluded_subpackages_are_left_out() {
        let package = Package {
            name: "acme".into(),
            path: "src/acme".into(),
            module: false,
            found_by: "project.name",
            excluded: vec!["acme.sub".to_owned()],
        };
        let mut files: Vec<String> = [
            "src/acme/__init__.py",
            "src/acme/core.py",
            "src/acme/core.pyi",
            "src/acme/sub/__init__.py",
            "src/acme/sub/deep.py",
            "src/acme/my-scripts/run.py",
            "src/acme/data.json",
            "src/acmeish/__init__.py",
        ]
        .map(str::to_owned)
        .into();
        files.sort();
        let found: Vec<(String, String, bool)> = modules(&package, &files)
            .into_iter()
            .map(|module| (module.name, module.path, module.package))
            .collect();
        assert_eq!(
            found,
            [
                ("acme".into(), "src/acme/__init__.py".into(), true),
                ("acme.core".into(), "src/acme/core.pyi".into(), false),
            ]
        );
    }
}
