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
//!    a custom extractor is known by its program (`node`, `python3`, `dotnet`), and any other may read any.
//! 3. [`within_reach`]: a lockfile pins the directory it is in and those below it, so it concerns an extraction reading
//!    a scope only when it is at, above or inside a path of that scope.

use crate::extractors::{Ecosystem, Packages};
use serde_json::Value;
use std::path::Path;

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

/// The programs a custom extractor's command starts that read one ecosystem's installed packages, by file stem.
const PROGRAMS: [(&str, Ecosystem); 17] = [
    ("node", Ecosystem::JavaScript),
    ("npx", Ecosystem::JavaScript),
    ("tsx", Ecosystem::JavaScript),
    ("ts-node", Ecosystem::JavaScript),
    ("bun", Ecosystem::JavaScript),
    ("bunx", Ecosystem::JavaScript),
    ("python", Ecosystem::Python),
    ("python3", Ecosystem::Python),
    ("py", Ecosystem::Python),
    ("uv", Ecosystem::Python),
    ("poetry", Ecosystem::Python),
    ("ruby", Ecosystem::Ruby),
    ("bundle", Ecosystem::Ruby),
    ("php", Ecosystem::Php),
    ("dotnet", Ecosystem::DotNet),
    ("cargo", Ecosystem::Rust),
    ("go", Ecosystem::Go),
];

/// What an extraction may read, as far as lockfiles are concerned: whose installed packages, and where.
pub(super) struct Reads {
    packages: Packages,
    /// Its scope, repository-relative; `None` when it may read the whole revision.
    scope: Option<Vec<String>>,
}

impl Reads {
    /// What an extraction with `definition` may read.
    pub(super) fn of(definition: &Value) -> Self {
        let packages = match &definition["extractor"] {
            Value::String(id) => crate::extractors::packages(id),
            extractor => program_packages(extractor["command"][0].as_str().unwrap_or_default()),
        };
        Self {
            packages,
            scope: super::effective_scope(definition),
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

/// Rule 3: whether `lockfile`'s directory is at, above or inside a path of `scope` (anywhere, without one).
fn within_reach(lockfile: &str, scope: Option<&[String]>) -> bool {
    let Some(scope) = scope else {
        return true;
    };
    let directory = lockfile.rsplit_once('/').map_or("", |(directory, _)| directory);
    let at_or_below = |path: &str, base: &str| base.is_empty() || path == base || path.starts_with(&format!("{base}/"));
    scope
        .iter()
        .any(|path| at_or_below(path, directory) || at_or_below(directory, path))
}

/// Whose installed packages a custom extractor started as `program` may read: its ecosystem's when [`PROGRAMS`] names
/// it, else any (a shell script may run anything).
fn program_packages(program: &str) -> Packages {
    let stem = Path::new(program).file_stem().and_then(|stem| stem.to_str()).unwrap_or_default();
    PROGRAMS
        .iter()
        .find(|(name, _)| *name == stem)
        .map_or(Packages::Any, |(_, ecosystem)| Packages::Of(std::slice::from_ref(ecosystem)))
}

#[cfg(test)]
mod tests {
    use super::Reads;
    use serde_json::json;

    #[test]
    fn a_lockfile_concerns_an_extraction_only_when_it_may_pin_what_it_reads() {
        let dotnet = Reads::of(&json!({"extractor": "dotnet-public-api", "inputs": {"project": "src/App/App.csproj"}}));
        let shell = Reads::of(&json!({"extractor": {"command": ["sh", "-c", "exit 1"]}}));
        let node = Reads::of(&json!({"extractor": {"command": ["node", "extract.mjs"]}}));
        // 1. A custom renderer's lockfile is Projections' own, whatever reads it.
        for reads in [&dotnet, &shell, &node] {
            assert!(!reads.concerns(".github/projections/surface/renderer/package-lock.json"));
            assert!(!reads.concerns("packages/app/.projections/view/yarn.lock"));
        }
        // 2. Another ecosystem's lockfile can't pin what it reads; a shell command may read any.
        assert!(!dotnet.concerns("package-lock.json"));
        assert!(dotnet.concerns("src/App/packages.lock.json"));
        assert!(shell.concerns("package-lock.json") && shell.concerns("Cargo.lock"));
        assert!(node.concerns("package-lock.json") && !node.concerns("poetry.lock"));
        // 3. Only one at, above or inside what it reads.
        let scoped = Reads::of(&json!({"extractor": {"command": ["node", "extract.mjs"]}, "execution": {"scope": ["packages/server"]}}));
        assert!(scoped.concerns("package-lock.json"));
        assert!(scoped.concerns("packages/server/package-lock.json"));
        assert!(scoped.concerns("packages/server/tools/package-lock.json"));
        assert!(!scoped.concerns("packages/front/package-lock.json"));
        assert!(!scoped.concerns("packages/server-old/package-lock.json"));
    }
}
