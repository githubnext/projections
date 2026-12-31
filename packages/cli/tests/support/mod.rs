//! What every test that runs the CLI, a runner or the Inspector's service shares: a per-user cache of its own under
//! Cargo's temporary directory for integration tests, never the user's, so nothing a test runs (a failed extraction's
//! log, unpacked helpers, workspaces) lands in `~/Library/Caches/projections` or `~/.cache/projections`. Kept between
//! runs, so helpers are unpacked once. `tests/execution.rs` checks that no test reaches the CLI another way.
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

use projections_cli::runtime::{ExecutionPolicy, Runner};

/// Writes `contents` to `path`, creating the directories it's in first, as a projection's folder
/// (`.projections/<id>/projection.json`) needs.
pub fn write(path: impl AsRef<std::path::Path>, contents: impl AsRef<[u8]>) -> std::io::Result<()> {
    if let Some(parent) = path.as_ref().parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, contents)
}

/// The per-user cache the tests use.
pub fn cache() -> PathBuf {
    PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("projections-cache")
}

/// The CLI, with [`cache`] as its per-user cache (`PROJECTIONS_CACHE_DIR`), which a test may still set otherwise.
pub fn projections() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_projections"));
    command.env(projections_cli::cache::VARIABLE, cache());
    command
}

/// A runner of `root`, in this process, with [`cache`] as its per-user cache.
pub fn runner(root: PathBuf, trust: bool) -> Runner {
    Runner::new(root, trust).with_cache_base(&cache())
}

/// Installs the project's own Prisma in the repository at `root`, as a project installs its packages, and has Git ignore
/// it, as a project does: this workspace's `prisma` package's manifest and schema engine, which `prisma-schema` reads a
/// Prisma 5–7 schema with. Call it after `git init`.
pub fn install_prisma(root: &Path) {
    let installed = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../node_modules/prisma");
    for file in ["package.json", "build/prisma_schema_build_bg.wasm"] {
        let to = root.join("node_modules/prisma").join(file);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        // A link where the file system allows one: every repository a test makes has the same engine.
        if std::fs::hard_link(installed.join(file), &to).is_err() {
            std::fs::copy(installed.join(file), &to).unwrap();
        }
    }
    let exclude = root.join(".git/info/exclude");
    std::fs::create_dir_all(exclude.parent().unwrap()).unwrap();
    let mut ignored = std::fs::OpenOptions::new().create(true).append(true).open(exclude).unwrap();
    std::io::Write::write_all(&mut ignored, b"\nnode_modules\n").unwrap();
}

/// The execution policy of an Inspector a test starts: the default, with [`cache`] as its per-user cache.
pub fn policy() -> ExecutionPolicy {
    ExecutionPolicy {
        cache_base: Some(cache()),
        ..ExecutionPolicy::default()
    }
}

/// Whether the Java built-ins' programs are published for this source checkout, publishing them first with
/// `packages/extractors/sdk-java/scripts/publish.mjs --only programs`, which needs Node and a JDK 17 or newer and
/// rewrites them only when they changed. Tests publish one at a time, holding a lock under Cargo's temporary directory,
/// so none rewrites a program while another runs it.
pub fn java_programs() -> bool {
    let lock = std::fs::File::create(PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("java-programs.lock")).unwrap();
    lock.lock().unwrap();
    let published = Command::new(std::env::var("PROJECTIONS_NODE").unwrap_or_else(|_| "node".into()))
        .arg(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../extractors/sdk-java/scripts/publish.mjs"))
        .args(["--only", "programs"])
        .status()
        .is_ok_and(|status| status.success());
    lock.unlock().unwrap();
    published
}
