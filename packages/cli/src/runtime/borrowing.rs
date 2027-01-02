//! Which lockfiles concern an extraction: those whose packages it may read. A copy of a commit that isn't prepared
//! borrows the working tree's installed packages, so when a lockfile differs between the two, what the extraction read
//! may not be what the commit pins, and the extraction is approximate and its failure says so. A lockfile that can't
//! change what this extractor reads says nothing about either, so it is left out, by three rules:
//!
//! 1. [`projections_own`]: a lockfile under a definition directory (`.github/projections`, `.projections`) pins
//!    Projections' own packages there, a custom renderer's or an extractor's, which come with the definition, never
//!    with the examined commit.
//! 2. [`of_its_ecosystems`]: a lockfile of an ecosystem whose packages the extractor doesn't read (a `package-lock.json`
//!    for a .NET build) can't change what it reads. A built-in says whose it reads ([`crate::extractors::packages`]);
//!    a custom extractor may read any, whatever its program: a Python script can read `node_modules`.
//! 3. [`within_reach`]: a lockfile pins the directory it is in and those below it, so it concerns an extraction reading
//!    a scope only when it is at, above or inside a path of that scope: of the scope as the examined revision resolves
//!    its globs ([`Reads::resolved`]), or, without that revision, of the directory each glob starts in ([`reach`]).

use super::scope::Entry;
use crate::extractors::{Ecosystem, Packages, RevisionFiles};
use serde_json::Value;

/// The lockfiles a revision's installed packages are pinned by, each with its ecosystem.
pub(super) const LOCKFILES: [(&str, Ecosystem); 14] = [
    ("package-lock.json", Ecosystem::JavaScript),
    ("npm-shrinkwrap.json", Ecosystem::JavaScript),
    ("pnpm-lock.yaml", Ecosystem::JavaScript),
    ("yarn.lock", Ecosystem::JavaScript),
    ("bun.lock", Ecosystem::JavaScript),
    ("bun.lockb", Ecosystem::JavaScript),
    ("Cargo.lock", Ecosystem::Rust),
    ("go.sum", Ecosystem::Go),
    ("packages.lock.json", Ecosystem::DotNet),
    ("poetry.lock", Ecosystem::Python),
    ("uv.lock", Ecosystem::Python),
    ("Pipfile.lock", Ecosystem::Python),
    ("Gemfile.lock", Ecosystem::Ruby),
    ("composer.lock", Ecosystem::Php),
];

/// What an extraction may read, as far as lockfiles are concerned: whose installed packages, and where.
pub(super) struct Reads {
    packages: Packages,
    /// Where its scope reaches, repository-relative paths; `None` when it may read the whole revision.
    scope: Option<Vec<String>>,
}

impl Reads {
    /// What an extraction with `definition` of `revision` may read (of any revision, without it). A built-in reads its
    /// own ecosystems' installed packages, with a script or without (a script runs its tools only as the definition's
    /// inputs say), and none when its inputs have it run no tool (a NuGet import).
    pub(super) fn of(definition: &Value, revision: Option<&dyn RevisionFiles>) -> Self {
        let packages = match crate::extractors::builtin(definition) {
            Some(id) if crate::extractors::runs_no_tool(id, &definition["inputs"]) => Packages::Of(&[]),
            Some(id) => crate::extractors::packages(id, &definition["inputs"], revision),
            None => Packages::Any,
        };
        Self {
            packages,
            scope: super::effective_scope(definition).map(|scope| reach(&scope)),
        }
    }

    /// What it may read with its scope as a revision resolves it (`resolved`, repository-relative, its globs matched to
    /// the paths they match there, as [`super::revision::Revision::scope`] gives it), rather than where its globs start.
    pub(super) fn resolved(self, resolved: Option<&[String]>) -> Self {
        Self {
            scope: resolved.map(<[String]>::to_vec),
            ..self
        }
    }

    /// Whether `lockfile` (repository-relative) concerns the extraction: all three rules hold.
    pub(super) fn concerns(&self, lockfile: &str) -> bool {
        !projections_own(lockfile) && of_its_ecosystems(lockfile, self.packages) && within_reach(lockfile, self.scope.as_deref())
    }
}

/// Rule 1: whether `lockfile` is under a definition directory of any project, pinning Projections' own packages.
fn projections_own(lockfile: &str) -> bool {
    let path = format!("/{lockfile}");
    crate::project::DIRECTORIES
        .iter()
        .any(|directory| path.contains(&format!("/{directory}/")))
}

/// Rule 2: whether `lockfile` pins packages of an ecosystem whose packages `packages` says the extractor reads.
fn of_its_ecosystems(lockfile: &str, packages: Packages) -> bool {
    let name = lockfile.rsplit('/').next().unwrap_or(lockfile);
    match (packages, LOCKFILES.iter().find(|(known, _)| *known == name)) {
        (Packages::Any, _) | (_, None) => true,
        (Packages::Of(ecosystems), Some((_, ecosystem))) => ecosystems.contains(ecosystem),
    }
}

/// Where a declared scope reaches without a revision to resolve its globs: each path as it is, and each glob as the
/// directory it starts in, before its first segment with a wildcard (`packages/*/src` reaches `packages`, `**/x` the
/// whole revision), so a lockfile any path it matches may be under is within reach.
fn reach(scope: &[Entry]) -> Vec<String> {
    scope
        .iter()
        .map(|entry| {
            let path = entry.as_str();
            if !entry.is_glob() {
                return path.to_owned();
            }
            path.split('/')
                .take_while(|segment| !super::scope::is_glob(segment))
                .collect::<Vec<_>>()
                .join("/")
        })
        .collect()
}

/// Rule 3: whether `lockfile`'s directory is at, above or inside a path of `scope` (anywhere, without one).
fn within_reach(lockfile: &str, scope: Option<&[String]>) -> bool {
    let Some(scope) = scope else {
        return true;
    };
    let directory = lockfile.rsplit_once('/').map_or("", |(directory, _)| directory);
    // Without allocating: a resolved glob can name thousands of paths, each checked for every lockfile.
    let at_or_below =
        |path: &str, base: &str| base.is_empty() || path.strip_prefix(base).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    scope
        .iter()
        .any(|path| at_or_below(path, directory) || at_or_below(directory, path))
}

#[cfg(test)]
mod tests {
    use super::Reads;
    use serde_json::json;

    #[test]
    fn a_lockfile_concerns_an_extraction_only_when_it_may_pin_what_it_reads() {
        let dotnet = Reads::of(
            &json!({"extractor": "dotnet-public-api", "inputs": {"project": "src/App/App.csproj"}}),
            None,
        );
        let shell = Reads::of(&json!({"extractor": {"command": ["sh", "-c", "exit 1"]}}), None);
        let node = Reads::of(&json!({"extractor": {"command": ["node", "extract.mjs"]}}), None);
        // 1. A custom renderer's lockfile is Projections' own, whatever reads it.
        for reads in [&dotnet, &shell, &node] {
            assert!(!reads.concerns(".github/projections/surface/renderer/package-lock.json"));
            assert!(!reads.concerns("packages/app/.projections/view/yarn.lock"));
        }
        // 2. Another ecosystem's lockfile can't pin what a built-in reads; a custom command may read any, whatever its
        // program.
        assert!(!dotnet.concerns("package-lock.json"));
        assert!(dotnet.concerns("src/App/packages.lock.json"));
        assert!(shell.concerns("package-lock.json") && shell.concerns("Cargo.lock"));
        assert!(node.concerns("package-lock.json") && node.concerns("poetry.lock"));
        // 3. Only one at, above or inside what it reads.
        let scoped = Reads::of(
            &json!({"extractor": {"command": ["node", "extract.mjs"]}, "execution": {"scope": ["packages/server"]}}),
            None,
        );
        assert!(scoped.concerns("package-lock.json"));
        assert!(scoped.concerns("packages/server/package-lock.json"));
        assert!(scoped.concerns("packages/server/tools/package-lock.json"));
        assert!(!scoped.concerns("packages/front/package-lock.json"));
        assert!(!scoped.concerns("packages/server-old/package-lock.json"));
    }

    #[test]
    fn a_lockfile_is_within_reach_of_the_paths_a_scopes_glob_matches() {
        let definition = json!({"extractor": {"command": ["node", "extract.mjs"]}, "execution": {"scope": ["packages/*/src"]}});
        // Without a revision, a glob reaches the directory it starts in.
        let unresolved = Reads::of(&definition, None);
        assert!(unresolved.concerns("packages/api/package-lock.json"));
        assert!(unresolved.concerns("package-lock.json"));
        assert!(!unresolved.concerns("tools/package-lock.json"));
        // With one, the paths it matches there.
        let resolved = Reads::of(&definition, None).resolved(Some(&["packages/api/src".to_owned()]));
        assert!(resolved.concerns("packages/api/package-lock.json"));
        assert!(resolved.concerns("packages/api/src/package-lock.json"));
        assert!(!resolved.concerns("packages/web/package-lock.json"));
        // A glob that matches nothing there leaves only what is above the path naming nothing in reach: the root's.
        let nothing = Reads::of(&definition, None).resolved(Some(&[super::super::scope::NOTHING.to_owned()]));
        assert!(!nothing.concerns("packages/api/package-lock.json"));
        assert!(nothing.concerns("package-lock.json"));
        assert!(
            Reads::of(
                &json!({"extractor": {"command": ["node", "x.mjs"]}, "execution": {"scope": ["**/src"]}}),
                None
            )
            .concerns("packages/api/package-lock.json")
        );
    }

    #[test]
    fn a_built_in_that_runs_no_tool_reads_no_installed_package_with_a_script_or_without() {
        let inputs = json!({"assetsPaths": ["obj/project.assets.json"]});
        let import = Reads::of(&json!({"extractor": "nuget-dependencies", "inputs": inputs}), None);
        let scripted = Reads::of(
            &json!({"extractor": {"builtin": "nuget-dependencies", "script": "nuget.star"}, "inputs": inputs}),
            None,
        );
        let restore = Reads::of(&json!({"extractor": "nuget-dependencies", "inputs": {}}), None);
        let scripted_restore = Reads::of(
            &json!({"extractor": {"builtin": "nuget-dependencies", "script": "nuget.star"}, "inputs": {}}),
            None,
        );
        assert!(!import.concerns("packages.lock.json"));
        assert!(!scripted.concerns("packages.lock.json"));
        assert!(restore.concerns("packages.lock.json"));
        // A script runs `dotnet restore` only as the definition says: it reads .NET's packages alone, as the built-in does.
        assert!(scripted_restore.concerns("packages.lock.json"));
        assert!(!scripted_restore.concerns("package-lock.json"));
    }

    /// A revision of `files` under the project.
    struct Files(Vec<(&'static str, &'static str)>);

    impl crate::extractors::RevisionFiles for Files {
        fn files(&self) -> Vec<String> {
            self.0.iter().map(|(path, _)| (*path).to_owned()).collect()
        }

        fn read(&self, paths: &[String]) -> Vec<Option<String>> {
            let text = |path: &String| self.0.iter().find(|(file, _)| file == path).map(|(_, text)| (*text).to_owned());
            paths.iter().map(text).collect()
        }
    }

    #[test]
    fn a_javascript_lockfile_concerns_prisma_schema_only_where_its_installed_prisma_reads_a_schema() {
        let definition = json!({"extractor": "prisma-schema"});
        let prisma_8 = Files(vec![("schema.prisma", "// use prisma-8\n"), ("contract.json", "{}")]);
        assert!(!Reads::of(&definition, Some(&prisma_8)).concerns("package-lock.json"));
        let prisma_6 = Files(vec![("schema.prisma", "model User {\n  id Int @id\n}\n")]);
        assert!(Reads::of(&definition, Some(&prisma_6)).concerns("package-lock.json"));
        // Any revision's schemas may be earlier ones.
        assert!(Reads::of(&definition, None).concerns("package-lock.json"));
    }
}
