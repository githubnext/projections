//! The build needs of one application's package, for a proposal that reads one rather than every package of the
//! repository as `typescript-public-api` does: a NestJS application's, by the build need rule
//! ([`super::imports::needed`]) both share. And, by the same rule, whether what a failed extraction couldn't find is
//! a package's build output ([`unbuilt_output`]), so its failure says it needs a build rather than an install.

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

/// What a failed extraction said it couldn't find.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Missing<'a> {
    /// A module specifier or `compilerOptions.types` entry the compiler couldn't resolve (`@acme/types/globals`).
    Specifier(&'a str),
    /// A file that isn't there, project-relative (`packages/core/dist/index.js`, or one in an installed package's
    /// directory: `node_modules/@acme/core/dist/index.js`).
    File(&'a str),
}

/// A package of the repository whose build output a failed extraction couldn't find.
#[derive(Debug)]
pub(crate) struct UnbuiltOutput {
    name: String,
    directory: String,
    file: String,
}

impl UnbuiltOutput {
    /// What it means for the failure, in place of what installing packages would do: it needs a build, which only a
    /// prepare step makes in each revision's workspace.
    pub(crate) fn note(&self) -> String {
        let Self { name, directory, file } = self;
        let package = if directory.is_empty() { "it" } else { directory.as_str() };
        format!(
            "{file} is build output of {name}, a package of this repository, and isn't built here: no install makes it, so declare a prepare step that builds {package} in {}, which runs in each revision's workspace (with --trust).",
            super::imports::environment_file()
        )
    }
}

/// The first of `missing` that is build output of one of the repository's packages (from `manifests`, project-relative,
/// read under `project`, a revision's checkout) that isn't there: what the build need rule ([`super::imports::needed`])
/// says a revision needs built. A specifier names a package whose files it reaches, as the compiler resolves it, aren't
/// there; a file lies where a package's build puts an entry point it declares and that isn't there.
pub(crate) fn unbuilt_output(project: &Path, manifests: &[&String], missing: &[Missing<'_>]) -> Option<UnbuiltOutput> {
    let workspace = super::imports::workspace_packages(project, manifests);
    let there = |file: &String| project.join(file).is_file();
    missing.iter().find_map(|missing| match missing {
        Missing::Specifier(specifier) => {
            let (name, subpath) = super::imports::split(specifier);
            let package = workspace.get(name)?;
            let (targets, reached) = Reader::Compiler.reached(package, &subpath);
            let first = targets.first().filter(|_| !reached.iter().any(there))?;
            Some(UnbuiltOutput {
                name: name.to_owned(),
                directory: package.directory.clone(),
                file: first.clone(),
            })
        }
        Missing::File(file) => {
            let file = installed_file(&workspace, file).unwrap_or_else(|| (*file).to_owned());
            if project.join(&file).exists() {
                return None;
            }
            let (name, package) = workspace
                .iter()
                .filter(|(_, package)| package.directory.is_empty() || file.starts_with(&format!("{}/", package.directory)))
                .max_by_key(|(_, package)| package.directory.len())?;
            builds(project, package, &file).then(|| UnbuiltOutput {
                name: name.clone(),
                directory: package.directory.clone(),
                file,
            })
        }
    })
}

/// Whether `file`, which isn't there, is `package`'s build output: in the directory (never the package's own) where an
/// entry point it declares, which isn't there either, is built (`dist/`, for `./dist/index.d.ts`).
fn builds(project: &Path, package: &super::imports::Workspace, file: &str) -> bool {
    package.entry_points().any(|target| {
        // A pattern's targets are a directory's files: the part before its `*` says which.
        let fixed = target.split('*').next().unwrap_or_default();
        let directory = tsconfig::parent(fixed);
        let unbuilt = if fixed.len() < target.len() {
            !project.join(directory).is_dir()
        } else {
            !project.join(target).exists()
        };
        directory != package.directory && unbuilt && file.starts_with(&format!("{directory}/"))
    })
}

/// `file` in an installed package's directory (`node_modules/@acme/core/dist/index.js`) as the path in the repository
/// package of that name it links to (`packages/core/dist/index.js`).
fn installed_file(workspace: &std::collections::BTreeMap<String, super::imports::Workspace>, file: &str) -> Option<String> {
    let (_, installed) = file.rsplit_once("node_modules/")?;
    let (name, rest) = super::imports::split(installed);
    let package = workspace.get(name)?;
    tsconfig::join(&package.directory, &rest)
}
