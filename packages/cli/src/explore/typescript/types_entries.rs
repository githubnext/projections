//! The build need rule ([`super::imports::needed`]) for a tsconfig's `compilerOptions.types`: the compiler includes
//! each entry by name and fails the whole program (TS2688) on one it can't find, imported or not. An entry is looked up
//! as a package in `node_modules`, never through `compilerOptions.paths`; with `typeRoots` set, only under those
//! directories (a `node_modules` one, or one holding a directory per entry). Like an import, one that reaches only a
//! package's build output that no revision has needs that package built. `typeRoots` alone needs nothing: the compiler
//! skips a directory that isn't there.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::imports::{Reached, Reader, TypesEntry, Workspace, split};
use super::tsconfig::{Tsconfig, join};

/// The directory installed packages are in.
const INSTALLED: &str = "node_modules";

/// The files under a type root that hold an entry, after its path there, in the order the compiler tries them.
const UNDER_A_ROOT: [&str; 3] = [".d.ts", "/index.d.ts", "/package.json"];

/// The file under a type root a build would put an entry's declarations in, after its path there, which a need names.
const BUILT_UNDER_A_ROOT: &str = "/index.d.ts";

/// Where looking up a `compilerOptions.types` entry in one place leads.
enum Lookup<'a> {
    /// To a committed file: it resolves at every revision.
    Committed,
    /// Only to build output of the repository's package `name`: `target`, the first file, which the working tree may
    /// have built (`local`).
    Unbuilt { name: &'a str, target: String, local: bool },
    /// Neither: not one of the repository's packages, or nothing there.
    Elsewhere,
}

/// Of `dependencies` (the repository's packages a package depends on, by name), each a `compilerOptions.types` entry of
/// `config` reaches only through build output no revision has (none of it among `listed`), with what it reaches. None
/// for Node, which never reads them: only the compiler (`reader`) fails the whole program on one it can't find.
pub(super) fn unbuilt<'a>(
    project: &Path,
    listed: &BTreeSet<&str>,
    dependencies: &BTreeMap<&'a str, &Workspace>,
    config: &Tsconfig,
    reader: Reader,
) -> Vec<(&'a str, Reached)> {
    let Some(types) = config.types.as_ref().filter(|_| reader == Reader::Compiler) else {
        return Vec::new();
    };
    types
        .entries
        .iter()
        .filter_map(|entry| {
            let lookup = match &config.type_roots {
                Some(roots) => under_roots(project, listed, dependencies, roots, entry),
                None => installed(project, listed, dependencies, entry),
            };
            let Lookup::Unbuilt { name, target, local } = lookup else {
                return None;
            };
            let entry = Some(TypesEntry {
                tsconfig: types.tsconfig.clone(),
                entry: entry.clone(),
            });
            Some((name, Reached { target, local, entry }))
        })
        .collect()
}

/// Where an `entry` looked up as an installed package leads, when it names one of `dependencies`: to its files, as an
/// import of it does.
fn installed<'a>(project: &Path, listed: &BTreeSet<&str>, dependencies: &BTreeMap<&'a str, &Workspace>, entry: &str) -> Lookup<'a> {
    let (name, subpath) = split(entry);
    let Some((name, package)) = dependencies.get_key_value(name) else {
        return Lookup::Elsewhere;
    };
    let (targets, reached) = Reader::Compiler.reached(package, &subpath);
    let Some(first) = targets.first() else {
        return Lookup::Elsewhere;
    };
    if reached.iter().any(|file| listed.contains(file.as_str())) {
        Lookup::Committed
    } else {
        Lookup::Unbuilt {
            name,
            target: first.clone(),
            local: reached.iter().any(|file| project.join(file).is_file()),
        }
    }
}

/// Where an `entry` looked up under each of `roots` in turn leads: to a committed file under any of them, else to the
/// first that is build output of one of `dependencies` (a `node_modules` root, or a directory of one of those packages
/// under which nothing is committed).
fn under_roots<'a>(
    project: &Path,
    listed: &BTreeSet<&str>,
    dependencies: &BTreeMap<&'a str, &Workspace>,
    roots: &[String],
    entry: &str,
) -> Lookup<'a> {
    let mut first = Lookup::Elsewhere;
    for root in roots {
        let lookup = match installed_name(root, entry) {
            Some(name) => installed(project, listed, dependencies, &name),
            None => under_root(project, listed, dependencies, root, entry),
        };
        match lookup {
            Lookup::Committed => return Lookup::Committed,
            Lookup::Unbuilt { .. } if matches!(first, Lookup::Elsewhere) => first = lookup,
            Lookup::Unbuilt { .. } | Lookup::Elsewhere => {}
        }
    }
    first
}

/// Where an `entry` looked up under the directory `root` leads.
fn under_root<'a>(
    project: &Path,
    listed: &BTreeSet<&str>,
    dependencies: &BTreeMap<&'a str, &Workspace>,
    root: &str,
    entry: &str,
) -> Lookup<'a> {
    let files: Vec<String> = UNDER_A_ROOT
        .iter()
        .filter_map(|suffix| join(root, &format!("{entry}{suffix}")))
        .collect();
    if files.iter().any(|file| listed.contains(file.as_str())) {
        return Lookup::Committed;
    }
    match (
        output_of(listed, dependencies, root),
        join(root, &format!("{entry}{BUILT_UNDER_A_ROOT}")),
    ) {
        (Some(name), Some(target)) => Lookup::Unbuilt {
            name,
            target,
            local: files.iter().any(|file| project.join(file).is_file()),
        },
        _ => Lookup::Elsewhere,
    }
}

/// The package name an entry is under a `node_modules` root (`node_modules`, or a scope in one: `node_modules/@acme`).
fn installed_name(root: &str, entry: &str) -> Option<String> {
    let (parent, last) = root.rsplit_once('/').unwrap_or(("", root));
    if last == INSTALLED {
        Some(entry.to_owned())
    } else if last.starts_with('@') && parent.rsplit('/').next() == Some(INSTALLED) {
        Some(format!("{last}/{entry}"))
    } else {
        None
    }
}

/// The package of `dependencies` whose build output `root` is: the innermost whose directory holds it, when nothing
/// under it is committed.
fn output_of<'a>(listed: &BTreeSet<&str>, dependencies: &BTreeMap<&'a str, &Workspace>, root: &str) -> Option<&'a str> {
    let prefix = format!("{root}/");
    if listed.range(prefix.as_str()..).next().is_some_and(|file| file.starts_with(&prefix)) {
        return None;
    }
    dependencies
        .iter()
        .filter(|(_, package)| package.directory.is_empty() || prefix.starts_with(&format!("{}/", package.directory)))
        .max_by_key(|(_, package)| package.directory.len())
        .map(|(name, _)| *name)
}

/// What a need for `name`'s build, which `entry` reaches at its build output `target`, says: `about` it (that the
/// working tree has it built, the toolchain its build needs), and where the `package` is.
pub(super) fn message(entry: &TypesEntry, name: &str, target: &str, about: &str, package: &str) -> String {
    let TypesEntry { tsconfig, entry } = entry;
    format!(
        "compilerOptions.types in {tsconfig} names {entry}, of {name}, a package of this repository whose type definitions aren't committed ({target} is build output{about}): every revision a sweep or comparison reads needs {package} built first, so declare a prepare step that builds it in {}, which runs in each revision's workspace (with --trust); compilerOptions.paths doesn't map a types entry",
        super::imports::environment_file()
    )
}
